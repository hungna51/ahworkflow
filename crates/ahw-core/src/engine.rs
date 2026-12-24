//! Engine: moves jobs through the blocks of one workflow (plan.md section 3).
//! Covers T6 (one job per block per `step`, delivery by move or copy) and T7
//! (`run`: one tokio loop per block, up to `concurrency` jobs at once) and T8
//! (`retry` with backoff, pause on error, `pause` / `resume`). T9: kill recovery.
//! T14: `folder_watch`. T13: `split` into child jobs, `merge` in gather mode.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub use crate::actions::Actor;
use crate::context::{Context, Registration};
use crate::events::{self, Event, EventKind};
use crate::model::{Block, ModelError, Workflow};
use crate::registry::{self, DuplicateKind, RunInput};
use crate::store::{EngineLock, Queue, StoreError, copy_into, write_atomic};
use crate::types::PortTypes;
use tokio::task::JoinSet;

pub mod calling;
mod don;
mod listening;
mod parking;
mod sourcing;

pub use don::{DonState, check_ma_don, don_in, job_alive_in};
pub use parking::{ParkedJob, parked_in};

/// Text and json ports hold a value in `<port>/value.json`; every other port
/// holds files, and a block sees the port directory as the path.
pub(crate) const VALUE: &str = "value.json";

/// How often `run` looks at the queues. A separate `ahw trigger` process
/// only writes files, so polling is how the running engine sees them.
const POLL: Duration = Duration::from_millis(50);

/// A starting engine takes unfinished jobs for what a crash left, so it must not look while a
/// person's decision is half written. The app decides through its own `Engine`, hence static.
/// shortcut: one process only; `ahw approve` in another needs a lock file if it is ever used so.
static DECIDING: Mutex<()> = Mutex::new(());

/// Wait before retry number `n` (0-based): 1s, 2s, 4s... capped at 60s (spec A4).
fn backoff(n: u32) -> Duration {
    Duration::from_secs((1u64 << n.min(6)).min(60))
}

/// What a block does with its queue; stored in `state/blocks/<block>.json`.
/// A block with no file runs.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum BlockState {
    #[default]
    Running,
    /// A job ran out of retries; it waits at the front of the queue.
    PausedError { error: String },
    /// Paused by `ahw pause`.
    PausedManual,
}

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Registry(#[from] DuplicateKind),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("block `{0}` does not exist")]
    UnknownBlock(String),
    #[error("job `{0}` does not exist")]
    UnknownJob(String),
    #[error("`{0}` is not a usable ma_don")]
    BadDon(String),
    #[error("order `{0}` has a job already: pause or resume it")]
    DonHasJob(String),
    #[error("no job for order `{0}`")]
    UnknownDon(String),
    #[error("job `{job}` is not waiting for approval at block `{block}`")]
    NotWaiting { block: String, job: String },
    #[error("block `{block}`: {message}")]
    Block { block: String, message: String },
}

pub struct Engine {
    dir: PathBuf,
    /// The workflow as it is now; `reload` swaps it while the engine runs.
    wf: RwLock<Arc<Workflow>>,
    /// Older revisions read back from `state/revisions/`, for jobs pinned to them.
    past: Mutex<HashMap<u64, Arc<Workflow>>>,
    ctx: Context,
    _regs: Vec<Registration>,
    /// Held while a finished job is handed on; see `deliver`.
    delivery: Mutex<()>,
    /// Set by `abort`: jobs cut short stay inflight and no block pauses.
    aborted: AtomicBool,
    /// The plugin ceilings when the context has no app-wide `plugin.limits`.
    own_limits: Arc<crate::plugin_limits::PluginLimits>,
    /// Job -> its `ma_don`, read once from `runs/<job>/ma_don` (see `engine/don.rs`).
    don_of: Mutex<HashMap<String, Option<String>>>,
}

/// A job waiting at an `approval` block (`state/waiting/<block>/<job>.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    #[serde(skip)]
    pub block: String,
    #[serde(skip)]
    pub job: String,
    pub since_ms: u64,
    pub prompt: String,
}

/// The jobs waiting at `approval` blocks of the workflow in `dir`, oldest first; read from
/// disk, so a viewer needs no engine.
pub fn pending_in(dir: &Path) -> Result<Vec<Pending>, EngineError> {
    let mut all = Vec::new();
    let Ok(blocks) = fs::read_dir(dir.join("state").join("waiting")) else {
        return Ok(all);
    };
    for block in blocks.flatten() {
        let block_id = block.file_name().to_string_lossy().into_owned();
        for f in fs::read_dir(block.path())?.flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let Some(job) = name.strip_suffix(".json") else {
                continue;
            };
            let mut p: Pending = serde_json::from_slice(&fs::read(f.path())?)?;
            (p.block, p.job) = (block_id.clone(), job.to_owned());
            all.push(p);
        }
    }
    all.sort_by(|a, b| (a.since_ms, &a.job).cmp(&(b.since_ms, &b.job)));
    Ok(all)
}

/// `state/gather/<merge>/<parent>.json`: how many child jobs the merge waits for.
#[derive(Serialize, Deserialize)]
struct Gather {
    expected: u64,
}

impl Engine {
    /// Opens the workflow in `dir` with the built-in block types.
    pub fn open(dir: &Path) -> Result<Self, EngineError> {
        let ctx = Context::new();
        let mut regs = registry::register_builtins(&ctx)?;
        regs.push(registry::register_approval(&ctx)?);
        regs.push(registry::register_run_workflow(&ctx)?);
        Ok(Self {
            _regs: regs,
            ..Self::new(dir, ctx)?
        })
    }

    /// Keeps `regs` registered for as long as this engine lives.
    #[must_use]
    pub fn keeping(mut self, regs: Vec<crate::context::Registration>) -> Self {
        self._regs.extend(regs);
        self
    }

    /// Opens the workflow in `dir` with whatever block types `ctx` holds.
    pub fn new(dir: &Path, ctx: Context) -> Result<Self, EngineError> {
        let wf = Workflow::load(dir)?;
        wf.validate(&PortTypes::default())?;
        // Conversations that ran out while no engine was open go now (G12 item 12).
        crate::ai::keep::sweep(dir, crate::ai::keep::clock(&ctx).now_ms());
        Ok(Self {
            dir: dir.to_owned(),
            wf: RwLock::new(Arc::new(wf)),
            past: Mutex::new(HashMap::new()),
            ctx,
            _regs: Vec::new(),
            delivery: Mutex::new(()),
            aborted: AtomicBool::new(false),
            own_limits: Arc::default(),
            don_of: Mutex::default(),
        })
    }

    /// Creates a job at `block` from a text and/or a file and queues it.
    /// Takes no lock: a running engine finds the job on its next look.
    pub fn trigger(
        &self,
        block: &str,
        text: Option<&str>,
        file: Option<&Path>,
    ) -> Result<String, EngineError> {
        self.trigger_with(block, text, file, None)
    }

    fn trigger_with(
        &self,
        block: &str,
        text: Option<&str>,
        file: Option<&Path>,
        ma_don: Option<&str>,
    ) -> Result<String, EngineError> {
        let wf = self.current();
        let b = (wf.blocks.iter().find(|b| b.id == block))
            .ok_or_else(|| EngineError::UnknownBlock(block.to_owned()))?;
        self.refuse_source(b)?;
        self.new_job(block, text, file.as_slice(), ma_don)
    }

    /// Creates jobs at `block` from a text and any number of files, as the
    /// block's `files_per_job` says: `each` (default) one job per file, each
    /// with the text; `all` one job with every file. No file: one job.
    pub fn trigger_files(
        &self,
        block: &str,
        text: Option<&str>,
        files: &[&Path],
    ) -> Result<Vec<String>, EngineError> {
        let b = (self.current().blocks.iter().find(|b| b.id == block))
            .cloned()
            .ok_or_else(|| EngineError::UnknownBlock(block.to_owned()))?;
        self.refuse_source(&b)?;
        let all = self
            .config(&b)?
            .get("files_per_job")
            .and_then(Value::as_str)
            == Some("all");
        if all || files.is_empty() {
            return Ok(vec![self.new_job(block, text, files, None)?]);
        }
        files
            .iter()
            .map(|f| self.new_job(block, text, std::slice::from_ref(f), None))
            .collect()
    }

    fn new_job(
        &self,
        block: &str,
        text: Option<&str>,
        files: &[&Path],
        ma_don: Option<&str>,
    ) -> Result<String, EngineError> {
        let job = ulid::Ulid::generate().to_string();
        self.pin_revision(&job, self.current().revision)?;
        let made = (|| {
            // Before the job is queued, so a pause holds it from its first block.
            if let Some(m) = ma_don {
                write_atomic(
                    &self.dir.join("runs").join(&job).join("ma_don"),
                    m.as_bytes(),
                )?;
            }
            let inbox = self.workspace(block, &job).join("in");
            fs::create_dir_all(&inbox)?;
            if let Some(t) = text {
                fs::create_dir_all(inbox.join("text"))?;
                write_atomic(&inbox.join("text").join(VALUE), &serde_json::to_vec(t)?)?;
            }
            for f in files {
                copy_into(f, &inbox.join("file"))?;
            }
            self.enqueue(block, &job)?;
            // After it: a state file never points at a job that was not queued.
            if let Some(m) = ma_don
                && let Err(e) = self.bind_don(&job, m)
            {
                let _ = self.queue(block)?.remove(&job);
                return Err(e);
            }
            Ok(())
        })();
        if let Err(e) = made {
            let _ = fs::remove_dir_all(self.dir.join("runs").join(&job));
            let _ = fs::remove_dir_all(self.workspace(block, &job));
            return Err(e);
        }
        Ok(job)
    }

    /// The block's state; a running engine reads it before taking each job.
    pub fn block_state(&self, block: &str) -> Result<BlockState, EngineError> {
        let path = self.state_path(block);
        if !path.exists() {
            return Ok(BlockState::Running);
        }
        Ok(serde_json::from_slice(&fs::read(path)?)?)
    }

    /// Stops the block taking jobs; its queue stays as it is.
    /// Takes no lock, like `trigger`: a running engine sees the file.
    pub fn pause(&self, block: &str) -> Result<(), EngineError> {
        self.set_state(block, &BlockState::PausedManual)
    }

    /// Lets the block work its queue again, in order, whatever paused it.
    pub fn resume(&self, block: &str) -> Result<(), EngineError> {
        self.set_state(block, &BlockState::Running)
    }

    fn set_state(&self, block: &str, state: &BlockState) -> Result<(), EngineError> {
        if !self.current().blocks.iter().any(|b| b.id == block) {
            return Err(EngineError::UnknownBlock(block.to_owned()));
        }
        fs::create_dir_all(self.dir.join("state/blocks"))?;
        Ok(write_atomic(
            &self.state_path(block),
            &serde_json::to_vec(state)?,
        )?)
    }

    /// Runs one job at every running block that has one waiting; returns how many.
    pub fn step(&self) -> Result<usize, EngineError> {
        let _lock = EngineLock::acquire(&self.dir)?;
        self.recover()?;
        let wf = self.current();
        let mut ready = Vec::new();
        for b in &wf.blocks {
            if self.block_state(&b.id)? == BlockState::Running
                && !self.queue(&b.id)?.jobs()?.is_empty()
            {
                ready.push(b);
            }
        }
        for b in &ready {
            self.run_job(b)?;
        }
        Ok(ready.len())
    }

    /// Runs until `stop` is set: every block works its own queue, up to its
    /// `concurrency` jobs at once, and never waits for another block. Holds
    /// the engine lock while running.
    pub async fn run(self: Arc<Self>, stop: Arc<AtomicBool>) -> Result<(), EngineError> {
        let lock = EngineLock::acquire_running(&self.dir)?;
        self.run_locked(stop, lock).await
    }

    /// Like `run`, for a caller that took the engine lock itself, so it can
    /// report a lock held elsewhere before it starts a thread.
    pub async fn run_locked(
        self: Arc<Self>,
        stop: Arc<AtomicBool>,
        _lock: EngineLock,
    ) -> Result<(), EngineError> {
        self.recover()?;
        self.clear_halts();
        let clock = crate::ai::keep::clock(&self.ctx);
        let mut swept = clock.now_ms();
        let mut loops = JoinSet::new();
        let mut spawned = HashSet::new();
        loop {
            let stopping = stop.load(Ordering::Relaxed);
            // Once an hour the conversations that ran out are removed (G12 item 12).
            let now = clock.now_ms();
            if now.saturating_sub(swept) >= crate::ai::keep::HOUR_MS {
                crate::ai::keep::sweep(&self.dir, now);
                swept = now;
            }
            if !stopping {
                self.spawn_new(&mut loops, &mut spawned, &stop);
            }
            match tokio::time::timeout(POLL, loops.join_next()).await {
                Ok(Some(done)) => done.expect("block loop panicked")?,
                Ok(None) if stopping => return Ok(()),
                Ok(None) => tokio::time::sleep(POLL).await,
                Err(_) => {}
            }
            // A file caught mid-write, or one that does not validate, keeps the
            // workflow as it is; the next look tries again.
            if !stopping {
                let _ = self.reload();
            }
        }
    }

    /// Starts the loop (and folder watch) of every block that has none yet, and the
    /// listener task of every plugin that has none yet.
    fn spawn_new(
        self: &Arc<Self>,
        loops: &mut JoinSet<Result<(), EngineError>>,
        spawned: &mut HashSet<String>,
        stop: &Arc<AtomicBool>,
    ) {
        for b in &self.current().blocks {
            // One listener task per plugin, however many of its blocks there are (G7 item 2).
            // The NUL keeps its key apart from every block id.
            if let Some(meta) = crate::plugin::block_meta(&self.ctx, &b.kind)
                && spawned.insert(format!("\0listen:{}", meta.plugin))
            {
                let plugin = meta.plugin.clone();
                loops.spawn(Arc::clone(self).listen_loop(plugin, Arc::clone(stop)));
            }
            if !spawned.insert(b.id.clone()) {
                continue;
            }
            loops.spawn(Arc::clone(self).block_loop(b.clone(), Arc::clone(stop)));
            if b.kind == "folder_watch" {
                let (this, b, stop) = (Arc::clone(self), b.clone(), Arc::clone(stop));
                loops.spawn(async move {
                    tokio::task::spawn_blocking(move || this.watch(&b, &stop))
                        .await
                        .expect("folder watch panicked")
                });
            }
        }
    }

    /// Takes up `workflow.json` if its `revision` moved: jobs made from now on
    /// run by it, jobs already made keep the revision they are pinned to.
    fn reload(&self) -> Result<(), EngineError> {
        let next = Workflow::load(&self.dir)?;
        if next.revision == self.current().revision {
            return Ok(());
        }
        next.validate(&PortTypes::default())?;
        *self.wf.write().unwrap_or_else(PoisonError::into_inner) = Arc::new(next);
        Ok(())
    }

    fn current(&self) -> Arc<Workflow> {
        Arc::clone(&self.wf.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Kills the process blocks this engine runs now. Their jobs stay inflight
    /// with the block state untouched, as after a kill, so the next `run`
    /// recovers them. Call it again until `run` returns: a block can start
    /// between two calls.
    pub fn abort(&self) {
        self.aborted.store(true, Ordering::Relaxed);
        crate::plugin::kill_under(&self.dir);
    }

    fn aborted(&self) -> bool {
        self.aborted.load(Ordering::Relaxed)
    }

    /// Kill recovery (story 14): with the lock held, anything inflight was
    /// left by a dead engine. A job its block finished (`done.json`) is only
    /// delivered; any other goes back to its place in the queue to run again.
    fn recover(&self) -> Result<(), EngineError> {
        let _alone = DECIDING.lock().unwrap_or_else(PoisonError::into_inner);
        for b in &self.current().blocks {
            let q = self.queue(&b.id)?;
            for job in q.inflight()? {
                // Waiting for a person is not a crash: it stays where it is.
                if self.waiting_path(&b.id, &job).exists() || self.is_parked(&b.id, &job) {
                    continue;
                }
                if self.workspace(&b.id, &job).join("done.json").exists() {
                    let wf = self.workflow_for(&job)?;
                    self.deliver(&wf, block_in(&wf, &b.id)?, &job)?;
                    q.complete(&job)?;
                } else {
                    q.return_front(&job)?;
                }
            }
        }
        Ok(())
    }

    async fn block_loop(
        self: Arc<Self>,
        b: Block,
        stop: Arc<AtomicBool>,
    ) -> Result<(), EngineError> {
        let q = self.queue(&b.id)?;
        let mut running = JoinSet::new();
        loop {
            // Read per pass: a changed `concurrency` counts from the next take.
            let wf = self.current();
            let now = wf.blocks.iter().find(|n| n.id == b.id).unwrap_or(&b);
            let limit = now
                .config
                .get("concurrency")
                .and_then(Value::as_u64)
                .map_or(1, |n| n.max(1) as usize);
            // Read once per pass: a pause, by hand or by a failed job, stops
            // new takes; jobs already running finish.
            let open =
                !stop.load(Ordering::Relaxed) && self.block_state(&b.id)? == BlockState::Running;
            // A source block is held back by the jobs it already let out, not by `concurrency`.
            let source = self.source_of(now);
            while open && (source.is_some() || running.len() < limit) {
                let taken = match &source {
                    Some(plugin) => self.take_at_source(now, plugin, &q)?,
                    None => self.take_free(&q)?.map(|(job, _)| job),
                };
                let Some(job) = taken else { break };
                // A person decides it; parking takes no worker slot.
                if b.kind == "approval" {
                    self.park(&b, &job)?;
                    continue;
                }
                // So does waiting for the plugin.
                if self.is_wait_block(&b) {
                    self.park_at_wait(&b, &job)?;
                    continue;
                }
                let (this, block, queue) = (Arc::clone(&self), b.clone(), q.clone());
                running.spawn_blocking(move || {
                    this.run_taken(&block.id, &queue, &job)
                        .map_err(|e| (job, e))
                });
            }
            if running.is_empty() {
                if stop.load(Ordering::Relaxed) {
                    return Ok(());
                }
                tokio::time::sleep(POLL).await;
            } else if let Ok(Some(done)) = tokio::time::timeout(POLL, running.join_next()).await {
                // A failed job already paused the block in `run_taken`.
                let _ = done.expect("job panicked");
            }
        }
    }

    /// Watches the `path` of a `folder_watch` block until `stop`. Files there
    /// at start are ignored; each new file becomes a job, copied in, once its
    /// size and modified time have held still for `settle_ms`.
    fn watch(&self, b: &Block, stop: &AtomicBool) -> Result<(), EngineError> {
        let config = self.config(b)?;
        let fail = |message: String| EngineError::Block {
            block: b.id.clone(),
            message,
        };
        let dir = config.get("path").and_then(Value::as_str);
        let dir = self
            .dir
            .join(dir.ok_or_else(|| fail("`path` must be a string".into()))?);
        let settle =
            Duration::from_millis(config.get("settle_ms").and_then(Value::as_u64).unwrap_or(0));
        let (tx, rx) = std::sync::mpsc::channel();
        let mut watcher = notify::recommended_watcher(tx).map_err(|e| fail(e.to_string()))?;
        notify::Watcher::watch(&mut watcher, &dir, notify::RecursiveMode::NonRecursive)
            .map_err(|e| fail(format!("cannot watch {}: {e}", dir.display())))?;
        // Files already there, then files already turned into a job.
        let mut known: HashSet<OsString> = fs::read_dir(&dir)?
            .map(|e| e.map(|e| e.file_name()))
            .collect::<Result<_, _>>()?;
        type Seen = Option<(u64, Option<SystemTime>)>;
        let mut pending: HashMap<OsString, (Seen, Instant)> = HashMap::new();
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(POLL);
            for event in rx.try_iter().flatten() {
                for name in event.paths.iter().filter_map(|p| p.file_name()) {
                    // A file created again under a known name is new.
                    if event.kind.is_create() {
                        known.remove(name);
                    }
                    if !known.contains(name) {
                        pending
                            .entry(name.to_owned())
                            .or_insert((None, Instant::now()));
                    }
                }
            }
            let mut settled = Vec::new();
            pending.retain(|name, (seen, since)| {
                let Some(meta) = fs::metadata(dir.join(name)).ok().filter(|m| m.is_file()) else {
                    return false;
                };
                let now = Some((meta.len(), meta.modified().ok()));
                if *seen != now {
                    (*seen, *since) = (now, Instant::now());
                    return true;
                }
                if since.elapsed() < settle {
                    return true;
                }
                settled.push(name.clone());
                false
            });
            for name in settled {
                self.trigger(&b.id, None, Some(&dir.join(&name)))?;
                known.insert(name);
            }
        }
        Ok(())
    }

    fn run_job(&self, b: &Block) -> Result<(), EngineError> {
        let q = self.queue(&b.id)?;
        let Some((job, _)) = self.take_free(&q)? else {
            return Ok(());
        };
        if b.kind == "approval" {
            return self.park(b, &job);
        }
        if self.is_wait_block(b) {
            return self.park_at_wait(b, &job);
        }
        self.run_taken(&b.id, &q, &job)
    }

    /// Runs a job already taken from `q` at `block`, as that block is in the
    /// job's own revision, retrying up to its `retry`. Any error pauses the
    /// block (`paused_error`, `BlockPaused`); a job whose block failed goes
    /// back to the front of the queue.
    fn run_taken(&self, block: &str, q: &Queue, job: &str) -> Result<(), EngineError> {
        let result = self.emit(job, block, EventKind::Started).and_then(|()| {
            let ran = self.workflow_for(job).and_then(|wf| {
                self.execute_with_retry(block_in(&wf, block)?, job)?;
                Ok(wf)
            });
            match ran {
                Ok(wf) => self.finish(&wf, block, q, job),
                Err(e) if self.aborted() => Err(e),
                // `cancel` already took the job off the queue.
                Err(_) if self.is_cancelled(job) => Ok(()),
                // The block asked to wait for its plugin: the job stays inflight, parked.
                Err(_) if self.is_parked(block, job) => Ok(()),
                Err(e) => {
                    q.return_front(job)?;
                    Err(e)
                }
            }
        });
        if let Some(e) = result.as_ref().err().filter(|_| !self.aborted()) {
            let error = e.to_string();
            let state = BlockState::PausedError {
                error: error.clone(),
            };
            self.set_state(block, &state)?;
            self.emit(job, block, EventKind::BlockPaused { error })?;
        }
        result
    }

    fn execute_with_retry(&self, b: &Block, job: &str) -> Result<(), EngineError> {
        let retry = b.config.get("retry").and_then(Value::as_u64).unwrap_or(0);
        let mut tries = 0;
        loop {
            // The wait below may outlast an abort; do not start another try.
            if self.aborted() || self.is_cancelled(job) {
                return Err(EngineError::Block {
                    block: b.id.clone(),
                    message: "stopped by the host".to_owned(),
                });
            }
            match self.execute(b, job) {
                // A block that asked to wait did not fail: no retry (G7 item 18).
                Err(_)
                    if (tries as u64) < retry
                        && !self.aborted()
                        && !self.is_cancelled(job)
                        && !self.is_parked(&b.id, job) =>
                {
                    std::thread::sleep(backoff(tries));
                    tries += 1;
                }
                result => return result,
            }
        }
    }

    fn finish(&self, wf: &Workflow, block: &str, q: &Queue, job: &str) -> Result<(), EngineError> {
        if self.is_cancelled(job) {
            return Ok(());
        }
        write_atomic(&self.workspace(block, job).join("done.json"), b"{}")?;
        self.emit(job, block, EventKind::Finished)?;
        self.deliver(wf, block_in(wf, block)?, job)?;
        Ok(q.complete(job)?)
    }

    /// Runs the block on the job's `in/` and stores its result in `out/`.
    fn execute(&self, b: &Block, job: &str) -> Result<(), EngineError> {
        let fail = |message: String| EngineError::Block {
            block: b.id.clone(),
            message,
        };
        let ty =
            registry::get(&self.ctx, &b.kind).ok_or_else(|| fail(self.missing_type(&b.kind)))?;
        let ws = self.workspace(&b.id, job);
        fs::create_dir_all(ws.join("out"))?;
        let config = self.config(b)?;
        let inputs = read_inputs(&ws.join("in"))?;
        let _ = fs::remove_file(ws.join(crate::plugin::REPORT_FILE));
        let ran = (ty.run)(&RunInput {
            job,
            workspace: &ws,
            config: &config,
            inputs: &inputs,
        });
        self.log_tool_run(job, &b.id, &ws)?;
        let outputs = ran.map_err(fail)?;
        for (name, value) in outputs {
            let Some(port) = b.outputs.iter().find(|p| p.name == name) else {
                return Err(fail(format!("no output port `{name}`")));
            };
            let dir = ws.join("out").join(&name);
            fs::create_dir_all(&dir)?;
            match (port.port_type.as_str(), value.as_str()) {
                ("text" | "json", _) => {
                    write_atomic(&dir.join(VALUE), &serde_json::to_vec(&value)?)?
                }
                (_, Some(path)) => copy_into(&ws.join(path), &dir)?,
                _ => return Err(fail(format!("port `{name}` needs a path"))),
            }
        }
        Ok(())
    }

    fn waiting_path(&self, block: &str, job: &str) -> PathBuf {
        (self.dir.join("state").join("waiting").join(block)).join(format!("{job}.json"))
    }

    /// The job stays inflight at its `approval` block, marked waiting, so the block
    /// goes on with other jobs and a restart does not run it again.
    fn park(&self, b: &Block, job: &str) -> Result<(), EngineError> {
        let prompt = (self.config(b)?.get("prompt"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let since_ms = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let pending = Pending {
            block: String::new(),
            job: String::new(),
            since_ms,
            prompt: prompt.clone(),
        };
        let mark = self.waiting_path(&b.id, job);
        fs::create_dir_all(mark.parent().expect("waiting file has a folder"))?;
        write_atomic(&mark, &serde_json::to_vec(&pending)?)?;
        self.emit(job, &b.id, EventKind::AwaitingApproval { prompt })
    }

    /// Jobs waiting for a person at any `approval` block, oldest first.
    pub fn pending(&self) -> Result<Vec<Pending>, EngineError> {
        pending_in(&self.dir)
    }

    /// Approves `job` at `block`: its data goes out of `approved`.
    pub fn approve(&self, block: &str, job: &str, by: Actor) -> Result<(), EngineError> {
        self.decide(block, job, true, by, "")
    }

    /// Rejects `job` at `block`: its data goes out of `rejected` with `reason`.
    pub fn reject(
        &self,
        block: &str,
        job: &str,
        by: Actor,
        reason: Option<&str>,
    ) -> Result<(), EngineError> {
        self.decide(block, job, false, by, reason.unwrap_or_default())
    }

    /// Takes the waiting mark by renaming it, so of two decisions made together
    /// exactly one finds it; the loser gets `NotWaiting`.
    fn decide(
        &self,
        block: &str,
        job: &str,
        approved: bool,
        by: Actor,
        reason: &str,
    ) -> Result<(), EngineError> {
        let _alone = DECIDING.lock().unwrap_or_else(PoisonError::into_inner);
        let wf = self.workflow_for(job)?;
        let b = block_in(&wf, block)?;
        let mark = self.waiting_path(block, job);
        let claim = mark.with_extension("deciding");
        if b.kind != "approval" || fs::rename(&mark, &claim).is_err() {
            return Err(EngineError::NotWaiting {
                block: block.to_owned(),
                job: job.to_owned(),
            });
        }
        let done = (|| -> Result<(), EngineError> {
            let ws = self.workspace(block, job);
            let port = if approved { "approved" } else { "rejected" };
            let out = ws.join("out").join(port);
            fs::create_dir_all(&out)?;
            let input = b.inputs.first().map_or("in", |p| p.name.as_str());
            fs::copy(ws.join("in").join(input).join(VALUE), out.join(VALUE))?;
            let by = by.as_str().to_owned();
            let kind = if approved {
                EventKind::Approved { by }
            } else {
                write_atomic(
                    &out.join("reason.json"),
                    &serde_json::to_vec(&serde_json::json!({ "reason": reason }))?,
                )?;
                EventKind::Rejected {
                    by,
                    reason: reason.to_owned(),
                }
            };
            self.emit(job, block, kind)?;
            self.finish(&wf, block, &self.queue(block)?, job)
        })();
        match &done {
            Ok(()) => drop(fs::remove_file(&claim)),
            Err(_) => drop(fs::rename(&claim, &mark)),
        }
        done
    }

    /// Logs the `run.json` a process block left, as a `ToolRun` event.
    fn log_tool_run(&self, job: &str, block: &str, ws: &Path) -> Result<(), EngineError> {
        #[derive(Deserialize)]
        struct Report {
            command: Vec<String>,
            exit_code: Option<i32>,
            duration_ms: u64,
            outcome: String,
            stdout: String,
            stderr: String,
            truncated: bool,
            #[serde(default)]
            wait: Option<Value>,
        }
        let path = ws.join(crate::plugin::REPORT_FILE);
        let Ok(bytes) = fs::read(&path) else {
            return Ok(());
        };
        let r: Report = serde_json::from_slice(&bytes)?;
        let _ = fs::remove_file(path);
        if let Some(ask) = &r.wait {
            let key = ask["wait"].as_str().unwrap_or_default();
            let reason = ask["reason"].as_str().unwrap_or_default();
            self.park_plugin(block, job, key, reason)?;
        }
        self.emit(
            job,
            block,
            EventKind::ToolRun {
                command: r.command,
                exit_code: r.exit_code,
                duration_ms: r.duration_ms,
                outcome: r.outcome,
                stdout: r.stdout,
                stderr: r.stderr,
                truncated: r.truncated,
            },
        )
    }

    /// Cancels `job` and its child jobs `<job>.<n>`: queued ones leave their queue,
    /// running ones are killed, none is handed on and no block pauses. Workspaces
    /// and logs stay. Returns how many (job, block) pairs were cancelled.
    pub fn cancel(&self, job: &str) -> Result<usize, EngineError> {
        if !events::log_path(&self.dir, job).exists() {
            return Err(EngineError::UnknownJob(job.to_owned()));
        }
        let mine = |id: &str| {
            id == job
                || id
                    .strip_prefix(job)
                    .is_some_and(|rest| rest.starts_with('.'))
        };
        let wf = self.current();
        let mut hits = Vec::new();
        for b in &wf.blocks {
            let q = self.queue(&b.id)?;
            hits.extend(
                q.jobs()?
                    .into_iter()
                    .filter(|i| mine(i))
                    .map(|i| (&b.id, i, false)),
            );
            hits.extend(
                q.inflight()?
                    .into_iter()
                    .filter(|i| mine(i))
                    .map(|i| (&b.id, i, true)),
            );
        }
        // Marked first, so a block whose tool dies below does not count it a failure.
        let marks = self.dir.join("state").join("cancelled");
        fs::create_dir_all(&marks)?;
        write_atomic(&marks.join(job), b"")?;
        for (_, id, _) in &hits {
            write_atomic(&marks.join(id), b"")?;
        }
        for (block, id, running) in &hits {
            let q = self.queue(block)?;
            if *running {
                crate::plugin::kill_under(&self.workspace(block, id));
                let _ = q.complete(id);
                let mark = self.waiting_path(block, id);
                let _ = fs::remove_file(&mark);
                let _ = fs::remove_file(mark.with_extension("deciding"));
                let _ = fs::remove_file(self.parked_path(block, id));
            } else {
                q.remove(id)?;
            }
            self.emit(id, block, EventKind::Cancelled { running: *running })?;
        }
        // A gather merge waiting for this job's children has nothing to wait for.
        if let Ok(merges) = fs::read_dir(self.dir.join("state").join("gather")) {
            for m in merges.flatten() {
                let _ = fs::remove_file(m.path().join(format!("{job}.json")));
            }
        }
        Ok(hits.len())
    }

    /// Whether `job`, or the parent it is a child of, was cancelled.
    fn is_cancelled(&self, job: &str) -> bool {
        let marks = self.dir.join("state").join("cancelled");
        let mut id = job;
        loop {
            if marks.join(id).exists() {
                return true;
            }
            match id.rsplit_once('.') {
                Some((parent, _)) => id = parent,
                None => return false,
            }
        }
    }

    /// The block's config over its type's defaults; every key must be set.
    /// Why block type `kind` cannot run: its plugin is switched off, or nobody registered it.
    fn missing_type(&self, kind: &str) -> String {
        match crate::plugins::disabled_owner(&self.ctx, kind) {
            Some(plugin) => format!("plugin `{plugin}` đã tắt (loại khối `{kind}`)"),
            None => format!("unknown block type `{kind}`"),
        }
    }

    fn config(&self, b: &Block) -> Result<Map<String, Value>, EngineError> {
        let fail = |message: String| EngineError::Block {
            block: b.id.clone(),
            message,
        };
        let ty =
            registry::get(&self.ctx, &b.kind).ok_or_else(|| fail(self.missing_type(&b.kind)))?;
        let mut config = ty.config.clone();
        if let Value::Object(m) = &b.config {
            config.extend(m.clone());
        }
        // Empty as `ConfigField::validate` counts it: `null` or `""`.
        // `keep_key` of an `ai` block may be empty: that module does not keep (G12 item 2).
        // A `run_workflow` port left empty is a port nothing goes to.
        let may_be_empty = |key: &str| {
            (b.kind == "ai" && key == "keep_key")
                || (b.kind == "run_workflow" && matches!(key, "data_port" | "files_port"))
        };
        let empty = |(k, v): &(&String, &Value)| {
            (v.is_null() || v.as_str() == Some("")) && !may_be_empty(k)
        };
        if let Some((key, _)) = config.iter().find(empty) {
            return Err(fail(format!("config `{key}` is required")));
        }
        Ok(config)
    }

    /// Hands each output to the blocks wired to it: the last wire gets the
    /// data moved, earlier ones get a copy; unwired output stays in `out/`.
    /// Each step checks first, so running it again does not duplicate.
    fn deliver(&self, wf: &Workflow, b: &Block, job: &str) -> Result<(), EngineError> {
        // One delivery at a time: two children finishing together must not
        // both find the gather complete and queue the parent twice.
        let _one = self.delivery.lock().unwrap_or_else(PoisonError::into_inner);
        if b.kind == "split" {
            return self.fan_out(wf, b, job);
        }
        let mut reached = BTreeSet::new();
        for port in &b.outputs {
            let from = format!("{}.{}", b.id, port.name);
            let src = self.workspace(&b.id, job).join("out").join(&port.name);
            let wires: Vec<_> = wf.wires.iter().filter(|w| w.from == from).collect();
            for (i, w) in wires.iter().enumerate() {
                let (to_block, to_port) = w.to.split_once('.').unwrap_or_default();
                let last = i + 1 == wires.len();
                reached.extend(self.hand_over(wf, &src, to_block, to_port, job, last)?);
            }
        }
        for (block, job) in reached {
            if self.inputs_ready(wf, &block, &job) {
                self.enqueue(&block, &job)?;
            }
        }
        Ok(())
    }

    /// A finished `split`: each item of its list becomes the child job
    /// `<job>.<n>` (n from 1) at the blocks wired to it. Tells the gather merge
    /// behind it how many children to wait for; with none, the parent goes
    /// straight to that merge.
    fn fan_out(&self, wf: &Workflow, b: &Block, job: &str) -> Result<(), EngineError> {
        let fail = |message: String| EngineError::Block {
            block: b.id.clone(),
            message,
        };
        let items = self.workspace(&b.id, job).join("items");
        let count: u64 = fs::read_to_string(items.join("count"))?
            .trim()
            .parse()
            .map_err(|_| fail("the split left no item count".into()))?;
        let gather = wf.gather_for(&b.id).map(|m| m.id.as_str());
        if let Some(m) = gather {
            let dir = self.dir.join("state/gather").join(m);
            fs::create_dir_all(&dir)?;
            let state = serde_json::to_vec(&Gather { expected: count })?;
            write_atomic(&dir.join(format!("{job}.json")), &state)?;
        }
        let wires: Vec<_> = (wf.wires.iter())
            .filter(|w| {
                b.outputs
                    .iter()
                    .any(|p| w.from == format!("{}.{}", b.id, p.name))
            })
            .collect();
        let revision = self.job_revision(job)?;
        let mut to_enqueue = Vec::new();
        for n in 1..=count {
            let child = format!("{job}.{n}");
            if !wires.is_empty() {
                self.pin_revision(&child, revision)?;
                calling::inherit_depth(&self.dir, job, &child)?;
            }
            let src = items.join(n.to_string());
            let mut reached = BTreeSet::new();
            for (i, w) in wires.iter().enumerate() {
                let (to_block, to_port) = w.to.split_once('.').unwrap_or_default();
                let last = i + 1 == wires.len();
                reached.extend(self.hand_over(wf, &src, to_block, to_port, &child, last)?);
            }
            for (block, job) in reached {
                if self.inputs_ready(wf, &block, &job) {
                    to_enqueue.push((block, job));
                }
            }
        }
        // Enqueue every child together after all hand-overs finish so slow I/O on earlier children
        // does not stagger downstream starts across block-loop ticks.
        for (block, job) in to_enqueue {
            self.enqueue(&block, &job)?;
        }
        if let (0, Some(m)) = (count, gather) {
            self.enqueue(m, job)?;
        }
        Ok(())
    }

    /// Puts `src` where `to_block` expects `job`'s data for `to_port`: moved
    /// when `last`, else copied. A child job reaching a gather merge is filed
    /// under its parent. Returns the block and job to queue, if data arrived.
    fn hand_over(
        &self,
        wf: &Workflow,
        src: &Path,
        to_block: &str,
        to_port: &str,
        job: &str,
        last: bool,
    ) -> Result<Option<(String, String)>, EngineError> {
        let gather = (wf.blocks.iter()).any(|b| b.id == to_block && b.is_gather_merge());
        let (dest, to_job) = match job.rsplit_once('.') {
            Some((parent, n)) if gather => (
                self.workspace(to_block, parent).join("gather").join(n),
                parent,
            ),
            _ => (self.workspace(to_block, job).join("in").join(to_port), job),
        };
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir)?;
        }
        if !last {
            if src.exists() && !dest.exists() {
                copy_into(src, &dest)?;
            }
        } else if src.exists() {
            fs::rename(src, &dest)?;
        }
        Ok(dest
            .exists()
            .then(|| (to_block.to_owned(), to_job.to_owned())))
    }

    /// A branch-mode `merge` waits until every input port holds data for the
    /// job, a gather-mode one until every child job has delivered; every
    /// other block runs on whatever arrived.
    fn inputs_ready(&self, wf: &Workflow, block: &str, job: &str) -> bool {
        let Some(b) = wf.blocks.iter().find(|b| b.id == block) else {
            return true;
        };
        if b.is_gather_merge() {
            let file = self
                .dir
                .join("state/gather")
                .join(block)
                .join(format!("{job}.json"));
            let expected = fs::read(file)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Gather>(&bytes).ok());
            let have = fs::read_dir(self.workspace(block, job).join("gather"))
                .map_or(0, |d| d.count() as u64);
            return expected.is_some_and(|g| have >= g.expected);
        }
        let mode = b.config.get("mode").and_then(Value::as_str);
        if b.kind != "merge" || mode.unwrap_or("branch") != "branch" {
            return true;
        }
        let inbox = self.workspace(block, job).join("in");
        b.inputs.iter().all(|p| inbox.join(&p.name).exists())
    }

    /// Queues `job` at `block` unless the block already has it queued, running
    /// or done: a delivery repeated after a kill must not hand it over twice.
    fn enqueue(&self, block: &str, job: &str) -> Result<(), EngineError> {
        let q = self.queue(block)?;
        let has = |jobs: Vec<String>| jobs.iter().any(|j| j == job);
        let done = self.workspace(block, job).join("done.json").exists();
        if !done && !has(q.jobs()?) && !has(q.inflight()?) {
            q.push(job, b"{}")?;
            self.emit(job, block, EventKind::Queued)?;
        }
        Ok(())
    }

    /// The workflow revision `job` runs at (`runs/<job>/revision`). A job from
    /// before revisions were pinned runs at the current one.
    pub fn job_revision(&self, job: &str) -> Result<u64, EngineError> {
        match fs::read_to_string(self.dir.join("runs").join(job).join("revision")) {
            Ok(s) => Ok(s.trim().parse().unwrap_or(self.current().revision)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(self.current().revision),
            Err(e) => Err(e.into()),
        }
    }

    /// The workflow `job` runs by: its pinned revision, read back from
    /// `state/revisions/<n>.json` when the workflow has moved on since.
    fn workflow_for(&self, job: &str) -> Result<Arc<Workflow>, EngineError> {
        let revision = self.job_revision(job)?;
        let now = self.current();
        if revision == now.revision {
            return Ok(now);
        }
        let mut past = self.past.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(wf) = past.get(&revision) {
            return Ok(Arc::clone(wf));
        }
        let file = self.dir.join(format!("state/revisions/{revision}.json"));
        let wf = Arc::new(Workflow::load(&file)?);
        past.insert(revision, Arc::clone(&wf));
        Ok(wf)
    }

    fn pin_revision(&self, job: &str, revision: u64) -> Result<(), EngineError> {
        let dir = self.dir.join("runs").join(job);
        fs::create_dir_all(&dir)?;
        Ok(write_atomic(
            &dir.join("revision"),
            revision.to_string().as_bytes(),
        )?)
    }

    fn emit(&self, job: &str, block: &str, kind: EventKind) -> Result<(), EngineError> {
        Ok(events::record(
            &self.ctx,
            &self.dir,
            &Event::now(job, block, kind),
        )?)
    }

    fn queue(&self, block: &str) -> Result<Queue, EngineError> {
        Ok(Queue::open(&self.dir, block)?)
    }

    fn state_path(&self, block: &str) -> PathBuf {
        self.dir.join("state/blocks").join(format!("{block}.json"))
    }

    fn workspace(&self, block: &str, job: &str) -> PathBuf {
        self.dir.join("workspaces").join(block).join(job)
    }
}

/// `block` as it is in `wf`.
fn block_in<'a>(wf: &'a Workflow, block: &str) -> Result<&'a Block, EngineError> {
    (wf.blocks.iter().find(|b| b.id == block))
        .ok_or_else(|| EngineError::UnknownBlock(block.to_owned()))
}

/// Port name to the json value (text, json) or the port directory (files).
fn read_inputs(dir: &Path) -> Result<Map<String, Value>, EngineError> {
    let mut inputs = Map::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return Ok(inputs);
    };
    for e in entries {
        let e = e?;
        let value = e.path().join(VALUE);
        let v = if value.exists() {
            serde_json::from_slice(&fs::read(value)?)?
        } else {
            Value::String(e.path().to_string_lossy().into_owned())
        };
        inputs.insert(e.file_name().to_string_lossy().into_owned(), v);
    }
    Ok(inputs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_from_one_second_up_to_sixty() {
        let secs: Vec<u64> = (0..8).map(|n| backoff(n).as_secs()).collect();
        assert_eq!(secs, [1, 2, 4, 8, 16, 32, 60, 60]);
    }
}

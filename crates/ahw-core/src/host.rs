//! Runs the engine inside an application (G2 stories 9 and 17): the loop
//! lives on a background thread with its own `current_thread` runtime, and
//! every call here returns without waiting for it, except `stop` and `step`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::context::{Context, Registration};
use crate::engine::{Actor, Engine, EngineError, Pending};
use crate::registry;
use crate::store::{EngineLock, StoreError};

/// How long `stop` lets a running job finish before it kills plugin processes.
pub const STOP_GRACE: Duration = Duration::from_secs(5);

/// What the engine of this host is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Stopped,
    Running,
    /// `stop` is waiting for jobs to finish.
    Stopping,
    /// Another process (an `ahw run`, another app) holds the engine lock.
    LockedElsewhere,
    /// The engine thread ended on its own with this error.
    Failed(String),
}

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("another process runs this workflow")]
    LockedElsewhere,
    #[error("the engine is running; stop it first")]
    Running,
    #[error("the engine is stopping")]
    Stopping,
    #[error(transparent)]
    Engine(#[from] EngineError),
}

struct Running {
    stop: Arc<AtomicBool>,
    engine: Arc<Engine>,
    thread: JoinHandle<Result<(), EngineError>>,
}

#[derive(Default)]
struct Inner {
    run: Option<Running>,
    stopping: bool,
    failed: Option<String>,
}

/// One workflow folder, with an engine that can run in the background.
pub struct Host {
    dir: PathBuf,
    ctx: Context,
    _regs: Vec<Registration>,
    inner: Mutex<Inner>,
}

impl Host {
    /// A host with the built-in block types.
    pub fn open(dir: &Path) -> Result<Self, HostError> {
        let ctx = Context::new();
        let mut regs = registry::register_builtins(&ctx).map_err(EngineError::from)?;
        regs.push(registry::register_approval(&ctx).map_err(EngineError::from)?);
        regs.push(registry::register_run_workflow(&ctx).map_err(EngineError::from)?);
        Ok(Self {
            _regs: regs,
            ..Self::new(dir, ctx)
        })
    }

    /// A host with whatever block types `ctx` holds.
    pub fn new(dir: &Path, ctx: Context) -> Self {
        Self {
            dir: dir.to_owned(),
            ctx,
            _regs: Vec::new(),
            inner: Mutex::default(),
        }
    }

    /// Starts the engine on a background thread. Reads the workflow as it is
    /// now; recovers jobs a killed engine left inflight.
    pub fn start(&self) -> Result<(), HostError> {
        let mut inner = self.inner();
        if inner.stopping {
            return Err(HostError::Stopping);
        }
        if inner.run.is_some() {
            return Err(HostError::Running);
        }
        // Taken here, not in the thread, so a lock held elsewhere is an error now.
        let lock = EngineLock::acquire_running(&self.dir).map_err(locked)?;
        let engine = Arc::new(Engine::new(&self.dir, self.ctx.clone())?);
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (engine, stop) = (Arc::clone(&engine), Arc::clone(&stop));
            thread::Builder::new()
                .name("ahw-engine".to_owned())
                .spawn(move || {
                    tokio::runtime::Builder::new_current_thread()
                        .enable_time()
                        .build()?
                        .block_on(engine.run_locked(stop, lock))
                })
                .map_err(EngineError::from)?
        };
        inner.failed = None;
        inner.run = Some(Running {
            stop,
            engine,
            thread,
        });
        Ok(())
    }

    /// Stops the engine: no new jobs, jobs running now finish. A job still
    /// running after [`STOP_GRACE`] has its plugin processes killed and stays
    /// inflight, so the next start runs it again. Waits for all of that; other
    /// calls answer meanwhile (`status` says `Stopping`). Does nothing when stopped.
    pub fn stop(&self) -> Result<(), HostError> {
        let run = {
            let mut inner = self.inner();
            inner.failed = None;
            let Some(run) = inner.run.take() else {
                return Ok(());
            };
            inner.stopping = true;
            run
        };
        run.stop.store(true, Ordering::Relaxed);
        let deadline = Instant::now() + STOP_GRACE;
        while !run.thread.is_finished() {
            if Instant::now() >= deadline {
                run.engine.abort();
            }
            thread::sleep(Duration::from_millis(10));
        }
        let result = run.thread.join();
        self.inner().stopping = false;
        match result {
            Ok(result) => Ok(result?),
            Err(_) => Err(EngineError::Io(std::io::Error::other("engine thread panicked")).into()),
        }
    }

    /// Runs one job at every block that has one waiting; returns how many
    /// blocks. Only when the engine is stopped, and not behind another process.
    pub fn step(&self) -> Result<usize, HostError> {
        match self.status() {
            Status::Running => return Err(HostError::Running),
            Status::Stopping => return Err(HostError::Stopping),
            _ => {}
        }
        self.engine()?.step().map_err(|e| match e {
            EngineError::Store(e) => locked(e),
            e => e.into(),
        })
    }

    /// Stops the block taking jobs; takes effect on a running engine too.
    pub fn pause(&self, block: &str) -> Result<(), HostError> {
        Ok(self.engine()?.pause(block)?)
    }

    /// Lets the block take jobs again.
    pub fn resume(&self, block: &str) -> Result<(), HostError> {
        Ok(self.engine()?.resume(block)?)
    }

    /// Stops the job of order `ma_don` at its next block; a running engine obeys it.
    pub fn pause_don(&self, ma_don: &str) -> Result<(), HostError> {
        Ok(self.engine()?.pause_don(ma_don)?)
    }

    /// Lets the job of order `ma_don` go on.
    pub fn resume_don(&self, ma_don: &str) -> Result<(), HostError> {
        Ok(self.engine()?.resume_don(ma_don)?)
    }

    /// Creates the jobs of a trigger at `block` as its `files_per_job` says;
    /// returns their ids. A running engine picks them up.
    pub fn trigger(
        &self,
        block: &str,
        text: Option<&str>,
        files: &[&Path],
    ) -> Result<Vec<String>, HostError> {
        Ok(self.engine()?.trigger_files(block, text, files)?)
    }

    /// Starts the job of order `ma_don` at `block`; fails while the order's job is alive.
    pub fn trigger_don(
        &self,
        block: &str,
        text: Option<&str>,
        file: Option<&Path>,
        ma_don: &str,
    ) -> Result<String, HostError> {
        Ok(self.engine()?.trigger_don(block, text, file, ma_don)?)
    }

    /// Jobs waiting at `approval` blocks.
    pub fn pending(&self) -> Result<Vec<Pending>, HostError> {
        Ok(self.engine()?.pending()?)
    }

    /// Approves `job` at `block` as the user; works with the engine stopped or running.
    pub fn approve(&self, block: &str, job: &str) -> Result<(), HostError> {
        Ok(self.engine()?.approve(block, job, Actor::User)?)
    }

    /// Rejects `job` at `block` as the user, with an optional reason.
    pub fn reject(&self, block: &str, job: &str, reason: Option<&str>) -> Result<(), HostError> {
        Ok(self.engine()?.reject(block, job, Actor::User, reason)?)
    }

    /// Cancels `job` and its child jobs; a running tool is killed.
    pub fn cancel(&self, job: &str) -> Result<usize, HostError> {
        Ok(self.engine()?.cancel(job)?)
    }

    /// The engine's state now. When it is not running, asks the lock again each
    /// time, so a process that held it and exited is noticed.
    pub fn status(&self) -> Status {
        let mut inner = self.inner();
        if inner.stopping {
            return Status::Stopping;
        }
        if inner.run.as_ref().is_some_and(|r| !r.thread.is_finished()) {
            return Status::Running;
        }
        if let Some(run) = inner.run.take() {
            inner.failed = match run.thread.join() {
                Ok(Ok(())) => None,
                Ok(Err(e)) => Some(e.to_string()),
                Err(_) => Some("engine thread panicked".to_owned()),
            };
        }
        if let Some(error) = &inner.failed {
            return Status::Failed(error.clone());
        }
        match EngineLock::acquire(&self.dir) {
            Err(StoreError::Locked(_)) => Status::LockedElsewhere,
            _ => Status::Stopped,
        }
    }

    /// A fresh read of the workflow, so a call sees edits made since the last.
    fn engine(&self) -> Result<Engine, EngineError> {
        Engine::new(&self.dir, self.ctx.clone())
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The stops that closing the app starts (G2 V38): each host that runs stops on
/// its own thread, and the app exits when all are done or [`STOP_GRACE`] passed.
pub struct Shutdown {
    left: Arc<AtomicUsize>,
}

/// A host that runs or is stopping: quitting the app has to stop it.
fn is_busy(host: &Host) -> bool {
    matches!(host.status(), Status::Running | Status::Stopping)
}

impl Shutdown {
    /// True when any host runs or is stopping, so quitting would stop work (asks first).
    pub fn any_busy(hosts: &[Arc<Host>]) -> bool {
        hosts.iter().any(|h| is_busy(h))
    }

    /// Starts `stop` on every host that runs or is stopping; `None` when none
    /// does, so the app can exit now.
    pub fn begin(hosts: &[Arc<Host>]) -> Option<Self> {
        let busy: Vec<_> = hosts.iter().filter(|h| is_busy(h)).cloned().collect();
        if busy.is_empty() {
            return None;
        }
        let left = Arc::new(AtomicUsize::new(busy.len()));
        for host in busy {
            let left = Arc::clone(&left);
            thread::spawn(move || {
                // An error here changes nothing: the jobs stay inflight and run on reopen.
                let _ = host.stop();
                // A stop the Stop button began returns at once above; wait for it too.
                while host.status() == Status::Stopping {
                    thread::sleep(Duration::from_millis(10));
                }
                left.fetch_sub(1, Ordering::SeqCst);
            });
        }
        Some(Self { left })
    }

    /// The app may exit: every stop is done, or the caller's clock says
    /// `waited` reached [`STOP_GRACE`].
    pub fn may_exit(&self, waited: Duration) -> bool {
        waited >= STOP_GRACE || self.left.load(Ordering::SeqCst) == 0
    }
}

fn locked(e: StoreError) -> HostError {
    match e {
        StoreError::Locked(_) => HostError::LockedElsewhere,
        e => EngineError::from(e).into(),
    }
}

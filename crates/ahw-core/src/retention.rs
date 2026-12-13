//! Keeping and cleaning run data. `plan` lists finished jobs older than N days
//! and deletes nothing; `execute` moves them to the Recycle Bin one by one.
//! See `docs/specs/G5-khung-plugin-tro-ly/g5a-plan.md` section 6.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::events;
use crate::settings::SettingsStore;
use crate::store::Queue;

const DAY_MS: u64 = 86_400_000;

/// The only values the user can pick; `None` keeps everything forever.
pub const CHOICES: [u32; 3] = [7, 30, 90];

/// One job to clean: its run log and its work folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub workflow: String,
    pub job: String,
    pub bytes: u64,
    pub files: u64,
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub jobs: Vec<Item>,
    pub total_bytes: u64,
}

#[derive(Debug, Default)]
pub struct Done {
    pub removed: Vec<Item>,
    /// The job and why it could not be moved.
    pub failed: Vec<(Item, String)>,
    /// Jobs that came alive between `plan` and `execute`.
    pub skipped: Vec<Item>,
}

/// Where cleaned folders go; tests pass a fake that records the calls.
pub trait Remover {
    fn remove(&self, path: &Path) -> io::Result<()>;
}

/// Moves to the Recycle Bin (`trash` crate), so a mistake can be undone there.
pub struct TrashRemover;

impl Remover for TrashRemover {
    fn remove(&self, path: &Path) -> io::Result<()> {
        trash::delete(path).map_err(io::Error::other)
    }
}

/// Finished jobs of every workflow in `<data_dir>/workflows` whose last event
/// is older than `days`. A job with no readable event log has no age, so it is
/// never listed. Reads only.
pub fn plan(data_dir: &Path, now_ms: u64, days: u32) -> io::Result<Plan> {
    let cutoff = now_ms.saturating_sub(u64::from(days) * DAY_MS);
    let mut plan = Plan::default();
    for wf in workflow_dirs(data_dir)? {
        let alive = alive_jobs(&wf);
        let name = wf
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        for job in subdirs(&wf.join("runs")) {
            let Some(id) = job.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            let last = events::read(&wf, &id)
                .ok()
                .and_then(|e| e.iter().map(|e| e.time_ms).max());
            if last.is_none_or(|t| t >= cutoff) || is_alive(&alive, &id) {
                continue;
            }
            let mut paths = vec![job];
            for block in subdirs(&wf.join("workspaces")) {
                let dir = block.join(&id);
                if dir.is_dir() {
                    paths.push(dir);
                }
            }
            let (bytes, files) = paths.iter().fold((0, 0), |(b, f), p| {
                let (pb, pf) = measure(p);
                (b + pb, f + pf)
            });
            plan.total_bytes += bytes;
            plan.jobs.push(Item {
                workflow: name.clone(),
                job: id,
                bytes,
                files,
                paths,
            });
        }
    }
    plan.jobs
        .sort_by(|a, b| (&a.workflow, &a.job).cmp(&(&b.workflow, &b.job)));
    Ok(plan)
}

/// Removes each job of `plan`, one at a time. A job that failed is reported and
/// the rest go on. Queues are read again right before each job, so one that
/// started after `plan` is skipped.
pub fn execute(data_dir: &Path, plan: &Plan, remover: &dyn Remover) -> Done {
    let mut done = Done::default();
    for item in &plan.jobs {
        let wf = data_dir.join("workflows").join(&item.workflow);
        if is_alive(&alive_jobs(&wf), &item.job) {
            done.skipped.push(item.clone());
            continue;
        }
        let failure = item
            .paths
            .iter()
            .filter(|p| p.exists())
            .find_map(|p| remover.remove(p).err());
        match failure {
            None => done.removed.push(item.clone()),
            Some(e) => done.failed.push((item.clone(), e.to_string())),
        }
    }
    done
}

/// Saves how long finished jobs are kept: 7, 30 or 90 days, or `None` forever.
pub fn set_retention(store: &SettingsStore, days: Option<u32>) -> io::Result<()> {
    if days.is_some_and(|d| !CHOICES.contains(&d)) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "retention is 7, 30, 90 days or forever",
        ));
    }
    let mut s = store.get();
    s.retention_days = days;
    store.save(s)
}

/// Jobs in a queue or inflight of any block. A job waiting for approval and the
/// head job of a paused block sit in their block's queue, so they are here too.
fn alive_jobs(wf: &Path) -> HashSet<String> {
    let mut alive = HashSet::new();
    for block in subdirs(&wf.join("state").join("queues")) {
        if let Some(name) = block.file_name().and_then(|n| n.to_str())
            && let Ok(q) = Queue::open(wf, name)
        {
            alive.extend(q.jobs().unwrap_or_default());
            alive.extend(q.inflight().unwrap_or_default());
        }
    }
    for block in subdirs(&wf.join("state").join("inflight")) {
        if let Some(name) = block.file_name().and_then(|n| n.to_str())
            && let Ok(q) = Queue::open(wf, name)
        {
            alive.extend(q.inflight().unwrap_or_default());
        }
    }
    alive
}

/// The job itself or a parent of a live child (`<job>.<n>`, at any depth).
fn is_alive(alive: &HashSet<String>, job: &str) -> bool {
    let prefix = format!("{job}.");
    alive.iter().any(|a| a == job || a.starts_with(&prefix))
}

fn workflow_dirs(data_dir: &Path) -> io::Result<Vec<PathBuf>> {
    match fs::read_dir(data_dir.join("workflows")) {
        Ok(rd) => Ok(rd
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect()
}

/// Bytes and file count under `path`.
fn measure(path: &Path) -> (u64, u64) {
    let mut total = (0, 0);
    for e in fs::read_dir(path)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        let p = e.path();
        let (b, f) = if p.is_dir() {
            measure(&p)
        } else {
            (e.metadata().map_or(0, |m| m.len()), 1)
        };
        total = (total.0 + b, total.1 + f);
    }
    total
}

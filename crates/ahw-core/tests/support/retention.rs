//! Shared rig for the retention tests: a data folder with one workflow.

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::events::{self, Event, EventKind};
use ahw_core::store::Queue;

pub const DAY: u64 = 86_400_000;
pub const NOW: u64 = 1_800_000_000_000;

/// A data folder with one workflow `wf`.
pub struct Home(pub tempfile::TempDir);

impl Home {
    pub fn new() -> Self {
        let h = Self(tempfile::tempdir().unwrap());
        fs::create_dir_all(h.wf()).unwrap();
        h
    }
    pub fn root(&self) -> &Path {
        self.0.path()
    }
    pub fn wf(&self) -> PathBuf {
        self.root().join("workflows").join("wf")
    }
    /// A finished job whose last event is `age_days` old, with workspace files.
    pub fn job(&self, job: &str, age_days: u64, work: &[(&str, &str)]) {
        let ev = Event {
            time_ms: NOW - age_days * DAY,
            job: job.into(),
            block: "a".into(),
            kind: EventKind::Finished,
        };
        events::append(&self.wf(), &ev).unwrap();
        for (block, body) in work {
            let dir = self.wf().join("workspaces").join(block).join(job);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("out.txt"), body).unwrap();
        }
    }
    pub fn queue(&self, block: &str, job: &str) {
        Queue::open(&self.wf(), block)
            .unwrap()
            .push(job, b"{}")
            .unwrap();
    }
}

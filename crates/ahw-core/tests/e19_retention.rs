//! G5a T7: retention plan (E-19, E-20) and `set_retention`.
//! See `docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md`.

use std::fs;
use std::path::Path;

use ahw_core::events;
use ahw_core::retention::{plan, set_retention};
use ahw_core::settings::SettingsStore;
use ahw_core::store::Queue;

#[path = "support/retention.rs"]
#[allow(dead_code)]
mod rig;
use rig::{Home, NOW};

fn listed(home: &Home, days: u32) -> Vec<String> {
    plan(home.root(), NOW, days)
        .unwrap()
        .jobs
        .into_iter()
        .map(|i| i.job)
        .collect()
}

#[test]
fn e19_plan_lists_old_finished_jobs_with_real_sizes_and_deletes_nothing() {
    let h = Home::new();
    h.job("OLD", 40, &[("a", "12345"), ("b", "1234567")]);
    h.job("NEW", 10, &[("a", "x")]);
    // No events.jsonl: age unknown, never listed.
    fs::create_dir_all(h.wf().join("workspaces/a/NOLOG")).unwrap();
    fs::write(h.wf().join("workspaces/a/NOLOG/f"), "x").unwrap();

    let before = tree(h.root());
    let p = plan(h.root(), NOW, 30).unwrap();
    assert_eq!(tree(h.root()), before, "plan must not touch the disk");

    assert_eq!(p.jobs.len(), 1);
    let item = &p.jobs[0];
    assert_eq!((item.workflow.as_str(), item.job.as_str()), ("wf", "OLD"));
    let log = fs::metadata(events::log_path(&h.wf(), "OLD"))
        .unwrap()
        .len();
    assert_eq!(item.bytes, log + 12);
    assert_eq!(item.files, 3);
    assert_eq!(p.total_bytes, item.bytes);
}

fn tree(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            out.push(p.to_string_lossy().into_owned());
            if p.is_dir() {
                stack.push(p);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn e20_alive_jobs_are_never_listed() {
    let h = Home::new();
    for job in ["QUEUED", "INFLIGHT", "PAUSED", "AWAITING", "PARENT", "DONE"] {
        h.job(job, 40, &[("a", "x")]);
    }
    // The front job of a paused block, and a job waiting for approval, both
    // sit in their block's queue.
    h.queue("p", "PAUSED");
    h.queue("approve", "AWAITING");
    h.queue("a", "INFLIGHT");
    let (taken, _) = Queue::open(&h.wf(), "a").unwrap().take().unwrap().unwrap();
    assert_eq!(taken, "INFLIGHT");
    h.queue("a", "QUEUED");
    h.queue("g", "PARENT.2");

    assert_eq!(listed(&h, 30), ["DONE"]);
}

#[test]
fn set_retention_accepts_only_7_30_90_or_forever() {
    let h = Home::new();
    let (store, _) = SettingsStore::open(h.root().join("settings.json"));
    for days in [Some(7), Some(30), Some(90), None] {
        set_retention(&store, days).unwrap();
        assert_eq!(store.get().retention_days, days);
    }
    assert!(set_retention(&store, Some(15)).is_err());
    assert_eq!(store.get().retention_days, None);
}

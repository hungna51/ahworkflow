//! G5a T7: `execute` with a fake remover (E-21) and `ahw purge` (plan only).

use std::cell::RefCell;
use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use ahw_core::retention::{Remover, execute, plan};

#[path = "support/retention.rs"]
#[allow(dead_code)]
mod rig;
use rig::{Home, NOW};

/// Records every path it is asked to remove; fails for paths with `bad` in them.
struct Fake {
    seen: RefCell<Vec<String>>,
    bad: &'static str,
}

impl Remover for Fake {
    fn remove(&self, path: &Path) -> io::Result<()> {
        let p = path.to_string_lossy().into_owned();
        self.seen.borrow_mut().push(p.clone());
        if p.contains(self.bad) {
            return Err(io::Error::other("locked"));
        }
        Ok(())
    }
}

#[test]
fn e21_execute_goes_job_by_job_and_rechecks_the_queue() {
    let h = Home::new();
    for job in ["J1", "J2", "J3", "J4"] {
        h.job(job, 40, &[("a", "x")]);
    }
    let p = plan(h.root(), NOW, 30).unwrap();
    assert_eq!(p.jobs.len(), 4);
    // J4 gets queued after the plan was made.
    h.queue("a", "J4");

    let fake = Fake {
        seen: RefCell::new(Vec::new()),
        bad: "J2",
    };
    let done = execute(h.root(), &p, &fake);
    let names =
        |v: &[ahw_core::retention::Item]| v.iter().map(|i| i.job.clone()).collect::<Vec<_>>();
    assert_eq!(names(&done.removed), ["J1", "J3"]);
    assert_eq!(done.failed.len(), 1);
    assert_eq!(done.failed[0].0.job, "J2");
    assert!(done.failed[0].1.contains("locked"));
    assert_eq!(names(&done.skipped), ["J4"]);

    let seen = fake.seen.borrow();
    assert!(
        seen.iter().any(|p| p.contains("J3")),
        "went on after the failure"
    );
    assert!(
        !seen.iter().any(|p| p.contains("J4")),
        "queued job untouched"
    );
}

#[test]
fn purge_without_yes_only_prints_the_plan() {
    let h = Home::new();
    // Last event in 1970: older than any number of days.
    let ev = ahw_core::events::Event {
        time_ms: 1000,
        job: "OLD".into(),
        block: "a".into(),
        kind: ahw_core::events::EventKind::Finished,
    };
    ahw_core::events::append(&h.wf(), &ev).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .env("AHW_DATA_DIR", h.root())
        .args(["purge", "30"])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(out.status.success(), "{text}");
    assert!(text.contains("wf/OLD"), "{text}");
    assert!(text.contains("--yes"), "{text}");
    assert!(ahw_core::events::log_path(&h.wf(), "OLD").exists());
    let _ = fs::metadata(h.root());
}

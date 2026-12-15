//! QA gap tests for G5a T5: the purge line (`purge_as`) and `ahw actions` as a program.

use std::cell::RefCell;
use std::io;
use std::path::Path;
use std::process::Command;

use ahw_core::actions::{self, ActionLog, Actor, Filter};
use ahw_core::command::purge_as;
use ahw_core::context::Context;
use ahw_core::retention::{Remover, plan};

#[path = "support/retention.rs"]
#[allow(dead_code)]
mod rig;
use rig::{Home, NOW};

/// Fails for paths with `bad` in them.
struct Fake(&'static str, RefCell<u32>);

impl Remover for Fake {
    fn remove(&self, path: &Path) -> io::Result<()> {
        *self.1.borrow_mut() += 1;
        if path.to_string_lossy().contains(self.0) {
            return Err(io::Error::other("locked"));
        }
        Ok(())
    }
}

#[test]
fn qa_purge_is_one_line_and_a_failed_job_makes_it_not_ok() {
    let h = Home::new();
    for job in ["J1", "J2"] {
        h.job(job, 40, &[("a", "x")]);
    }
    let ctx = Context::new();
    let _reg = actions::provide(&ctx, ActionLog::open(h.root()));
    let p = plan(h.root(), NOW, 30).unwrap();
    let done = purge_as(
        &ctx,
        Actor::User,
        h.root(),
        &p,
        &Fake("J2", RefCell::default()),
    );
    assert_eq!((done.removed.len(), done.failed.len()), (1, 1));

    let lines = ActionLog::open(h.root()).read(&Filter::default());
    assert_eq!(lines.len(), 1, "one line for the whole purge");
    assert_eq!((lines[0].command.as_str(), lines[0].ok), ("purge", false));
    assert_eq!(lines[0].by, Actor::User);
}

#[test]
fn qa_ahw_actions_lists_newest_first_filters_and_refuses_a_bad_who() {
    let tmp = tempfile::tempdir().unwrap();
    let log = ActionLog::open(tmp.path());
    for (by, cmd, t) in [
        (Actor::User, "add_model", 1_000),
        (Actor::Assistant, "assign_all", 2_000),
    ] {
        let mut a = actions::Action::now(by, cmd, "model/m1", "x");
        a.time_ms = t;
        log.record(&a).unwrap();
    }
    let ahw = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_ahw"))
            .env("AHW_DATA_DIR", tmp.path())
            .args(args)
            .output()
            .unwrap()
    };
    let text = |args: &[&str]| String::from_utf8(ahw(args).stdout).unwrap();

    let all = text(&["actions"]);
    let order: Vec<_> = all.lines().map(|l| l.split('\t').nth(2).unwrap()).collect();
    assert_eq!(order, ["assign_all", "add_model"]);
    let only = text(&["actions", "user"]);
    assert_eq!(only.lines().count(), 1);
    assert!(only.contains("add_model"), "{only}");
    assert!(text(&["actions", "nobody"]).is_empty());
    assert_eq!(ahw(&["actions", "nobody"]).status.code(), Some(2));
}

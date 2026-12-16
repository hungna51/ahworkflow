//! G11 B1: a call into the source block of a plugin (tests.md RW-12 to RW-15, RW-22).

use std::fs;
use std::path::PathBuf;

use ahw_core::engine::Engine;
use ahw_core::registry;
use serde_json::{Value, json};

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod plugin;
use plugin::{ListenRig, wait_until};

#[path = "support/rw_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{answer, call, drain, drain_err, input, queued, wire};

/// A caller `wfa` beside the rig's workflow `wf`, sharing its context (and so its plugin).
fn caller(r: &ListenRig, block: &str, data: &str, files: &str) -> Engine {
    let dir = r.tmp.path().join("wfa");
    fs::create_dir_all(&dir).unwrap();
    let flow = json!({ "schema_version": 1,
        "blocks": [input("src", json!({ "files_per_job": "all" })), call("call", "wf", block, data, files)],
        "wires": [wire("src.text", "call.data"), wire("src.file", "call.files")] });
    fs::write(dir.join("workflow.json"), flow.to_string()).unwrap();
    Engine::new(&dir, r.ctx.clone()).unwrap()
}

fn wfa(r: &ListenRig) -> PathBuf {
    r.tmp.path().join("wfa")
}

fn wait() -> Value {
    json!({ "expect": "ready" })
}

#[test]
fn rw_12_calls_into_a_source_obey_max_in_flight_and_the_job_counts_until_it_ends() {
    let r = ListenRig::limited(&[wait()], &["echo"], json!({ "max_in_flight": 1 }));
    let _rw = registry::register_run_workflow(&r.ctx).unwrap();
    let a = caller(&r, "n1", "don", "tep");
    for n in 0..3 {
        a.trigger("src", Some(&format!("{n}")), None).unwrap();
    }
    drain(&a);
    assert_eq!(queued(&r.wf(), "n1").len(), 3);
    // `x` waits, so the first job stays in flight and the other two stay in the source.
    r.host.pause("x").unwrap();
    r.host.start().unwrap();
    wait_until("the first job to leave the source", || {
        r.jobs_at("x").len() == 1
    });
    std::thread::sleep(std::time::Duration::from_millis(600));
    assert_eq!(r.jobs_at("x").len(), 1, "one at a time");
    r.host.resume("x").unwrap();
    wait_until("all three to pass", || {
        r.jobs_at("x").len() == 3 && r.jobs_at("x").iter().all(|j| r.done("x", j))
    });
}

#[test]
fn rw_13_a_full_source_queue_refuses_the_call() {
    let r = ListenRig::sourced(&[wait()], &["echo"]);
    let _rw = registry::register_run_workflow(&r.ctx).unwrap();
    let q = r.wf().join("state/queues/n1");
    fs::create_dir_all(&q).unwrap();
    for n in 0..10_000 {
        fs::write(q.join(format!("{n:020}_J{n}.json")), b"{}").unwrap();
    }
    let a = caller(&r, "n1", "don", "tep");
    a.trigger("src", Some("t"), None).unwrap();
    let err = drain_err(&a).expect("refused");
    assert!(err.contains("hàng đợi đầy"), "{err}");
    assert_eq!(fs::read_dir(&q).unwrap().count(), 10_000);
}

#[test]
fn rw_14_without_a_listener_two_calls_make_two_jobs_and_the_listener_hears_nothing() {
    let r = ListenRig::sourced(&[wait()], &["echo"]);
    let _rw = registry::register_run_workflow(&r.ctx).unwrap();
    let a = caller(&r, "n1", "don", "tep");
    let jobs: Vec<String> = ["a", "a"]
        .iter()
        .map(|t| a.trigger("src", Some(t), None).unwrap())
        .collect();
    drain(&a);
    let made: Vec<String> = jobs
        .iter()
        .map(|j| answer(&wfa(&r), j)["job"].as_str().unwrap().to_owned())
        .collect();
    assert_ne!(made[0], made[1], "the same text twice is two jobs: no key");
    assert_eq!(queued(&r.wf(), "n1").len(), 2);
    assert!(
        !r.wf().join("state/sources").exists(),
        "no record for `ack` or `done`"
    );
    let origin: Value = rig::read_json(&r.wf().join("runs").join(&made[0]).join("origin.json"));
    assert_eq!(origin, json!({ "block": "n1", "plugin": "p" }));
    assert!(r.received().is_empty());
}

#[test]
fn rw_15_trigger_into_the_same_source_is_still_refused() {
    let r = ListenRig::sourced(&[wait()], &["echo"]);
    let b = Engine::new(&r.wf(), r.ctx.clone()).unwrap();
    let err = b.trigger("n1", Some("x"), None).unwrap_err().to_string();
    assert!(
        err.contains("module nguồn chỉ nhận job từ tiến trình nghe của plugin"),
        "{err}"
    );
}

#[test]
fn rw_22_a_call_into_a_block_after_a_source_is_not_counted_against_it() {
    let r = ListenRig::sourced(&[wait()], &["echo"]);
    let _rw = registry::register_run_workflow(&r.ctx).unwrap();
    let a = caller(&r, "x", "don", "tep");
    let f = r.tmp.path().join("f.txt");
    fs::write(&f, "x").unwrap();
    let job = a
        .trigger_files("src", Some("t"), &[f.as_path()])
        .unwrap()
        .remove(0);
    drain(&a);
    let jb = answer(&wfa(&r), &job)["job"].as_str().unwrap().to_owned();
    assert_eq!(queued(&r.wf(), "x"), std::slice::from_ref(&jb));
    assert!(!r.wf().join("runs").join(&jb).join("origin.json").exists());
}

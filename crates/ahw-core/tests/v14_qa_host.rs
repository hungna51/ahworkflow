//! QA gap tests for V14 (issue #67): behaviour of `stop` that the locked
//! V14 tests leave unchecked. Not a change to the locked suite.

use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::events;
use ahw_core::host::{Host, HostError, Status};
use ahw_core::store::Queue;
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn port(ty: &str) -> Value {
    json!([{ "name": ty, "type": ty }])
}

/// `a` (manual input, one job per file) -> `p` (sleeps 2 s).
fn slow_chain() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "config": { "files_per_job": "each" },
          "outputs": [{ "name": "text", "type": "text" }, { "name": "file", "type": "file" }] },
        { "id": "p", "kind": "process", "inputs": port("text"), "outputs": port("text"),
          "config": { "command": [PLUGIN, "sleep", "2"] } },
    ], "wires": [{ "from": "a.text", "to": "p.text" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn finished(wf: &Path, job: &str, block: &str) -> bool {
    let log = fs::read_to_string(events::log_path(wf, job)).unwrap_or_default();
    log.lines().any(|l| {
        l.contains("\"kind\":\"finished\"") && l.contains(&format!("\"block\":\"{block}\""))
    })
}

#[test]
fn stop_takes_no_new_job_and_other_calls_say_stopping() {
    let tmp = slow_chain();
    let files: Vec<_> = (1..=2)
        .map(|n| {
            let f = tempfile::NamedTempFile::new().unwrap();
            fs::write(f.path(), n.to_string()).unwrap();
            f
        })
        .collect();
    let paths: Vec<&Path> = files.iter().map(|f| f.path()).collect();
    let host = Host::open(tmp.path()).unwrap();
    let jobs = host.trigger("a", Some("x"), &paths).unwrap();
    assert_eq!(jobs.len(), 2);
    host.start().unwrap();
    let q = Queue::open(tmp.path(), "p").unwrap();
    wait_until("p to take a job", || !q.inflight().unwrap().is_empty());

    thread::scope(|s| {
        let stopper = s.spawn(|| host.stop());
        wait_until("Stopping", || host.status() == Status::Stopping);
        assert!(matches!(host.step(), Err(HostError::Stopping)));
        assert!(matches!(host.start(), Err(HostError::Stopping)));
        stopper.join().unwrap().unwrap();
    });

    let done = jobs.iter().filter(|j| finished(tmp.path(), j, "p")).count();
    assert_eq!(done, 1, "only the job already running may finish");
    assert!(q.inflight().unwrap().is_empty());
    assert_eq!(host.status(), Status::Stopped);
    // stopping a stopped host is a no-op
    host.stop().unwrap();
}

#[test]
fn start_twice_is_refused_not_a_second_engine() {
    let tmp = slow_chain();
    let host = Host::open(tmp.path()).unwrap();
    host.start().unwrap();
    assert!(matches!(host.start(), Err(HostError::Running)));
    host.stop().unwrap();
}

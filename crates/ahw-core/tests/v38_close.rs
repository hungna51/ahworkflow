//! V38: closing the app while the engine runs (G2 tests.md, V38-01 to V38-03).
//! The app's clock is a plain `Duration` passed to `may_exit`, so the 5 second
//! limit is checked without waiting for it.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::events;
use ahw_core::host::{Host, STOP_GRACE, Shutdown, Status};
use ahw_core::store::Queue;
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn port(ty: &str) -> Value {
    json!([{ "name": ty, "type": ty }])
}

/// `a` (manual input) -> `p` (the plugin, run as `mode`) -> `q` (echo).
fn chain(mode: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input",
          "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "p", "kind": "process", "inputs": port("text"), "outputs": port("text"),
          "config": { "command": [PLUGIN, mode] } },
        { "id": "q", "kind": "process", "inputs": port("text"), "outputs": port("text"),
          "config": { "command": [PLUGIN] } },
    ], "wires": [{ "from": "a.text", "to": "p.text" }, { "from": "p.text", "to": "q.text" }] });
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

fn inflight(wf: &Path, block: &str) -> Vec<String> {
    Queue::open(wf, block).unwrap().inflight().unwrap()
}

fn finished(wf: &Path, job: &str, block: &str) -> bool {
    let log = fs::read_to_string(events::log_path(wf, job)).unwrap_or_default();
    log.lines().any(|l| {
        l.contains("\"kind\":\"finished\"") && l.contains(&format!("\"block\":\"{block}\""))
    })
}

/// A running host whose job hangs in `p`.
fn hung() -> (tempfile::TempDir, Arc<Host>, String) {
    let tmp = chain("hang_once");
    let host = Arc::new(Host::open(tmp.path()).unwrap());
    host.start().unwrap();
    let job = host.trigger("a", Some("x"), &[]).unwrap().remove(0);
    wait_until("the job to be taken", || {
        !inflight(tmp.path(), "p").is_empty()
    });
    (tmp, host, job)
}

#[test]
fn v38_01_closing_while_running_stops_and_exits_when_done_or_after_5_seconds() {
    // A job that does not finish: the app waits 5 seconds on its clock, no more.
    let (_tmp, host, _job) = hung();
    let closing = Shutdown::begin(std::slice::from_ref(&host)).expect("a running host stops");
    wait_until("the host to say it is stopping", || {
        host.status() == Status::Stopping
    });
    assert!(!closing.may_exit(Duration::ZERO));
    assert!(!closing.may_exit(STOP_GRACE - Duration::from_millis(1)));
    assert!(closing.may_exit(STOP_GRACE), "exits after 5 seconds");

    // Nothing to wait for: exits as soon as the stop is done.
    let tmp = chain("echo");
    let idle = Arc::new(Host::open(tmp.path()).unwrap());
    idle.start().unwrap();
    let closing = Shutdown::begin(std::slice::from_ref(&idle)).expect("a running host stops");
    wait_until("the stop to be done", || closing.may_exit(Duration::ZERO));
    assert_eq!(idle.status(), Status::Stopped, "Stop was called");
}

#[test]
fn v38_02_closing_when_idle_exits_now() {
    assert!(Shutdown::begin(&[]).is_none());
    let tmp = chain("echo");
    let host = Arc::new(Host::open(tmp.path()).unwrap());
    assert!(Shutdown::begin(std::slice::from_ref(&host)).is_none());

    host.start().unwrap();
    host.stop().unwrap();
    assert!(Shutdown::begin(&[host]).is_none(), "a stopped host is idle");
}

#[test]
fn v38_03_the_job_running_at_close_runs_on_at_the_same_block_when_reopened() {
    let (tmp, host, job) = hung();
    let closing = Shutdown::begin(&[host]).unwrap();
    wait_until("the stop to be done", || closing.may_exit(Duration::ZERO));
    assert_eq!(inflight(tmp.path(), "p"), std::slice::from_ref(&job));
    assert!(!finished(tmp.path(), &job, "p"));

    let reopened = Host::open(tmp.path()).unwrap();
    reopened.start().unwrap();
    wait_until("the job to run on to the end", || {
        finished(tmp.path(), &job, "q")
    });
    reopened.stop().unwrap();
}

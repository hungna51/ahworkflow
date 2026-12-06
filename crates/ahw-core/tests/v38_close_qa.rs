//! QA edge cases for closing mid-run (issue #104), beyond the locked V38 set.

use std::fs;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::host::{Host, Shutdown, Status};
use ahw_core::store::Queue;
use serde_json::json;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn hung_host() -> (tempfile::TempDir, Arc<Host>) {
    let tmp = tempfile::tempdir().unwrap();
    let text = json!([{ "name": "text", "type": "text" }]);
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": text },
        { "id": "p", "kind": "process", "inputs": text, "outputs": text,
          "config": { "command": [PLUGIN, "hang_once"] } },
    ], "wires": [{ "from": "a.text", "to": "p.text" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let host = Arc::new(Host::open(tmp.path()).unwrap());
    host.start().unwrap();
    host.trigger("a", Some("x"), &[]).unwrap();
    wait_until("the job to be taken", || {
        !Queue::open(tmp.path(), "p")
            .unwrap()
            .inflight()
            .unwrap()
            .is_empty()
    });
    (tmp, host)
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn closing_after_the_stop_button_waits_for_that_stop() {
    let (_tmp, host) = hung_host();
    let button = {
        let host = Arc::clone(&host);
        thread::spawn(move || host.stop())
    };
    wait_until("the Stop button's stop", || {
        host.status() == Status::Stopping
    });

    let closing = Shutdown::begin(std::slice::from_ref(&host)).expect("a stopping host is busy");
    assert!(
        !closing.may_exit(Duration::ZERO),
        "the hung job is still running"
    );
    wait_until("the stop to end", || closing.may_exit(Duration::ZERO));
    assert_eq!(host.status(), Status::Stopped);
    button.join().unwrap().unwrap();
}

#[test]
fn closing_waits_only_for_the_running_hosts() {
    let (_a, running) = hung_host();
    let idle_dir = tempfile::tempdir().unwrap();
    fs::write(
        idle_dir.path().join("workflow.json"),
        json!({ "schema_version": 1, "blocks": [], "wires": [] }).to_string(),
    )
    .unwrap();
    let idle = Arc::new(Host::open(idle_dir.path()).unwrap());

    let closing = Shutdown::begin(&[idle.clone(), running.clone()]).expect("one host runs");
    wait_until("the stop to end", || closing.may_exit(Duration::ZERO));
    assert_eq!(running.status(), Status::Stopped);
    assert_eq!(idle.status(), Status::Stopped);
}

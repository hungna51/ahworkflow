//! QA gap tests for T7: default concurrency and the engine lock under `ahw run`.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::registry::{self, BlockType, Port};
use serde_json::{Map, json};

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn write_workflow(dir: &Path, blocks: serde_json::Value) {
    let wf = json!({ "schema_version": 1, "blocks": blocks, "wires": [] });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
}

struct Kill(std::process::Child);
impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn block_without_concurrency_runs_one_job_at_a_time() {
    let (now, peak) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let done = Arc::new(Mutex::new(0));
    let slow = {
        let (now, peak, done) = (now.clone(), peak.clone(), done.clone());
        BlockType {
            kind: "slow".to_owned(),
            inputs: vec![Port::new("text", "text")],
            outputs: Vec::new(),
            config: Map::new(),
            run: Arc::new(move |_| {
                peak.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(100));
                now.fetch_sub(1, Ordering::SeqCst);
                *done.lock().unwrap() += 1;
                Ok(Map::new())
            }),
        }
    };
    let tmp = tempfile::tempdir().unwrap();
    write_workflow(
        tmp.path(),
        json!([{ "id": "s", "kind": "slow", "inputs": [{ "name": "text", "type": "text" }] }]),
    );
    let ctx = Context::new();
    let _slow = registry::register(&ctx, slow).unwrap();
    let engine = Engine::new(tmp.path(), ctx).unwrap();
    for _ in 0..3 {
        engine.trigger("s", Some("t"), None).unwrap();
    }
    let stop = Arc::new(AtomicBool::new(false));
    let handle = {
        let stop = Arc::clone(&stop);
        thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .unwrap();
            rt.block_on(Arc::new(engine).run(stop)).unwrap();
        })
    };
    wait_until("all three jobs", || *done.lock().unwrap() == 3);
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
    assert_eq!(peak.load(Ordering::SeqCst), 1);
}

#[test]
fn second_ahw_run_on_the_same_workflow_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    write_workflow(
        tmp.path(),
        json!([{ "id": "a", "kind": "manual_input",
        "outputs": [{ "name": "file", "type": "file" }] }]),
    );
    let bin = env!("CARGO_BIN_EXE_ahw");
    let wf = tmp.path().to_str().unwrap();
    let _first = Kill(
        Command::new(bin)
            .args(["run", wf])
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    wait_until("the engine lock", || {
        tmp.path().join("state/engine.lock").exists()
    });
    let second = Command::new(bin).args(["run", wf]).output().unwrap();
    assert!(!second.status.success());
}

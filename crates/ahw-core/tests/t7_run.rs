//! T7: continuous run loop, independent branches, `concurrency`.

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::events;
use ahw_core::registry::{self, BlockType, Port};
use serde_json::{Map, Value, json};

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn workflow(blocks: Vec<Value>, wires: &[(&str, &str)]) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wires: Vec<Value> = wires
        .iter()
        .map(|(f, t)| json!({ "from": f, "to": t }))
        .collect();
    let wf = json!({ "schema_version": 1, "blocks": blocks, "wires": wires });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

fn source(id: &str) -> Value {
    json!({ "id": id, "kind": "manual_input", "outputs": [{ "name": "file", "type": "file" }] })
}

fn text_sink(id: &str, dir: &Path) -> Value {
    json!({ "id": id, "kind": "write_files", "config": { "dir": path(dir) },
        "inputs": [{ "name": "in", "type": "file" }] })
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// Runs `engine` on its own thread until `stop` is set.
fn spawn_engine(engine: Engine, stop: &Arc<AtomicBool>) -> JoinHandle<()> {
    let stop = Arc::clone(stop);
    thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(Arc::new(engine).run(stop)).unwrap();
    })
}

fn finished(wf: &Path, job: &str, block: &str) -> bool {
    let log = fs::read_to_string(events::log_path(wf, job)).unwrap_or_default();
    log.lines()
        .any(|l| l.contains("finished") && l.contains(&format!("\"block\":\"{block}\"")))
}

struct Kill(std::process::Child);
impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn t7_01_run_processes_a_job_triggered_by_another_process() {
    let dest = tempfile::tempdir().unwrap();
    let tmp = workflow(
        vec![source("a"), text_sink("b", dest.path())],
        &[("a.file", "b.in")],
    );
    let wf = tmp.path();
    let bin = env!("CARGO_BIN_EXE_ahw");
    let _run = Kill(
        Command::new(bin)
            .args(["run", path(wf)])
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    wait_until("the engine lock", || wf.join("state/engine.lock").exists());

    let data = wf.join("data.txt");
    fs::write(&data, "hello").unwrap();
    let out = Command::new(bin)
        .args(["trigger", path(wf), "a", "--file", path(&data)])
        .output()
        .unwrap();
    assert!(out.status.success());
    let job = String::from_utf8(out.stdout).unwrap().trim().to_owned();

    wait_until("the job to reach the end", || finished(wf, &job, "b"));
}

#[test]
fn t7_02_a_failing_branch_does_not_stop_the_other() {
    let dest = tempfile::tempdir().unwrap();
    let broken = json!({ "id": "x", "kind": "no_such_kind",
        "inputs": [{ "name": "in", "type": "file" }] });
    let tmp = workflow(
        vec![
            source("a1"),
            broken,
            source("a2"),
            text_sink("ok", dest.path()),
        ],
        &[("a1.file", "x.in"), ("a2.file", "ok.in")],
    );
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let data = wf.join("data.txt");
    fs::write(&data, "hello").unwrap();
    let bad = engine.trigger("a1", None, Some(&data)).unwrap();
    let good = engine.trigger("a2", None, Some(&data)).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let handle = spawn_engine(engine, &stop);

    wait_until("the healthy branch to finish", || finished(wf, &good, "ok"));
    wait_until("the broken block to pause", || {
        fs::read_to_string(events::log_path(wf, &bad)).is_ok_and(|l| l.contains("block_paused"))
    });
    assert!(!finished(wf, &bad, "x"));
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
}

#[test]
fn t7_03_concurrency_caps_parallel_jobs() {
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
                thread::sleep(Duration::from_millis(300));
                now.fetch_sub(1, Ordering::SeqCst);
                *done.lock().unwrap() += 1;
                Ok(Map::new())
            }),
        }
    };
    let tmp = workflow(
        vec![
            json!({ "id": "s", "kind": "slow", "config": { "concurrency": 3 },
            "inputs": [{ "name": "text", "type": "text" }] }),
        ],
        &[],
    );
    let ctx = Context::new();
    let _slow = registry::register(&ctx, slow).unwrap();
    let engine = Engine::new(tmp.path(), ctx).unwrap();
    for _ in 0..6 {
        engine.trigger("s", Some("t"), None).unwrap();
    }
    let stop = Arc::new(AtomicBool::new(false));
    let handle = spawn_engine(engine, &stop);

    wait_until("all six jobs", || *done.lock().unwrap() == 6);
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
    assert_eq!(peak.load(Ordering::SeqCst), 3);
}

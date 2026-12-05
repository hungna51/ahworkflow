//! QA gap tests for T8: default `retry`, unknown blocks, `resume` under
//! `step`, and queue order when several running jobs fail at once.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::context::{Context, Registration};
use ahw_core::engine::{BlockState, Engine};
use ahw_core::events;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use serde_json::{Map, Value, json};

/// The built-in types plus `flaky`: fails while `fail` is set, records passes.
fn flaky_ctx(
    fail: Arc<AtomicBool>,
    tries: Arc<AtomicUsize>,
    passed: Arc<Mutex<Vec<String>>>,
) -> (Context, Vec<Registration>) {
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "flaky".to_owned(),
                inputs: vec![Port::new("text", "text")],
                outputs: vec![Port::new("text", "text")],
                config: Map::new(),
                run: Arc::new(move |input| {
                    // Hold each job so concurrent takes overlap; the first
                    // try ends first, the way the front job often does.
                    let n = tries.fetch_add(1, Ordering::SeqCst);
                    thread::sleep(Duration::from_millis(if n == 0 { 50 } else { 300 }));
                    if fail.load(Ordering::SeqCst) {
                        return Err("planned failure".to_owned());
                    }
                    passed.lock().unwrap().push(input.job.to_owned());
                    Ok(input.inputs.clone())
                }),
            },
        )
        .unwrap(),
    );
    (ctx, regs)
}

/// A single `flaky` block `f` with `config`.
fn single(config: Value) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1,
        "blocks": [{ "id": "f", "kind": "flaky", "config": config,
            "inputs": [{ "name": "text", "type": "text" }],
            "outputs": [{ "name": "text", "type": "text" }] }],
        "wires": [] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

fn queue(wf: &Path) -> Vec<String> {
    Queue::open(wf, "f").unwrap().jobs().unwrap()
}

fn paused(wf: &Path, job: &str) -> bool {
    fs::read_to_string(events::log_path(wf, job))
        .unwrap_or_default()
        .contains("block_paused")
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn qa_retry_defaults_to_zero_so_one_failure_pauses() {
    let tmp = single(json!({}));
    let wf = tmp.path();
    let tries = Arc::new(AtomicUsize::new(0));
    let (ctx, _reg) = flaky_ctx(
        Arc::new(AtomicBool::new(true)),
        Arc::clone(&tries),
        Arc::default(),
    );
    let engine = Engine::new(wf, ctx).unwrap();
    let job = engine.trigger("f", Some("x"), None).unwrap();
    let start = Instant::now();

    assert!(engine.step().is_err());
    assert_eq!(tries.load(Ordering::SeqCst), 1);
    assert!(start.elapsed() < Duration::from_secs(1), "no backoff wait");
    assert!(matches!(
        engine.block_state("f").unwrap(),
        BlockState::PausedError { .. }
    ));
    assert_eq!(queue(wf), [job]);
}

#[test]
fn qa_pause_and_resume_reject_an_unknown_block() {
    let tmp = single(json!({}));
    let wf = tmp.path();
    let engine = Engine::new(wf, Context::new()).unwrap();
    assert!(engine.pause("nope").is_err());
    assert!(engine.resume("nope").is_err());
    for cmd in ["pause", "resume"] {
        let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
            .args([cmd, wf.to_str().unwrap(), "nope"])
            .output()
            .unwrap();
        assert!(
            !out.status.success(),
            "ahw {cmd} on an unknown block passed"
        );
    }
    assert!(!wf.join("state/blocks/nope.json").exists());
}

#[test]
fn qa_resume_after_error_lets_step_work_the_queue_in_order() {
    let tmp = single(json!({}));
    let wf = tmp.path();
    let fail = Arc::new(AtomicBool::new(true));
    let passed = Arc::new(Mutex::new(Vec::new()));
    let (ctx, _reg) = flaky_ctx(Arc::clone(&fail), Arc::default(), Arc::clone(&passed));
    let engine = Engine::new(wf, ctx).unwrap();
    let jobs: Vec<String> = (0..3)
        .map(|i| engine.trigger("f", Some(&i.to_string()), None).unwrap())
        .collect();
    assert!(engine.step().is_err());

    fail.store(false, Ordering::SeqCst);
    engine.resume("f").unwrap();
    assert_eq!(engine.block_state("f").unwrap(), BlockState::Running);
    for _ in 0..3 {
        assert_eq!(engine.step().unwrap(), 1);
    }
    assert_eq!(*passed.lock().unwrap(), jobs);
}

#[test]
fn qa_manual_pause_then_resume_under_step() {
    let tmp = single(json!({}));
    let wf = tmp.path();
    let tries = Arc::new(AtomicUsize::new(0));
    let (ctx, _reg) = flaky_ctx(
        Arc::new(AtomicBool::new(false)),
        Arc::clone(&tries),
        Arc::default(),
    );
    let engine = Engine::new(wf, ctx).unwrap();
    engine.trigger("f", Some("x"), None).unwrap();
    engine.pause("f").unwrap();
    assert_eq!(engine.step().unwrap(), 0);
    assert_eq!(tries.load(Ordering::SeqCst), 0);
    engine.resume("f").unwrap();
    assert_eq!(engine.step().unwrap(), 1);
    assert!(queue(wf).is_empty());
}

/// Two jobs run at once (`concurrency = 2`) and both fail: the queue must
/// still read first, second, third, so `resume` works it in the order queued.
#[test]
fn qa_concurrent_failures_keep_the_queue_order() {
    let tmp = single(json!({ "concurrency": 2 }));
    let wf = tmp.path();
    let fail = Arc::new(AtomicBool::new(true));
    let passed = Arc::new(Mutex::new(Vec::new()));
    let (ctx, _reg) = flaky_ctx(Arc::clone(&fail), Arc::default(), Arc::clone(&passed));
    let engine = Engine::new(wf, ctx).unwrap();
    let jobs: Vec<String> = (0..3)
        .map(|i| engine.trigger("f", Some(&i.to_string()), None).unwrap())
        .collect();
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
    wait_until("both running jobs to fail", || {
        paused(wf, &jobs[0]) && paused(wf, &jobs[1])
    });
    wait_until("both jobs back in the queue", || queue(wf).len() == 3);

    let order = queue(wf);
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
    assert_eq!(order, jobs, "queue order after two concurrent failures");
}

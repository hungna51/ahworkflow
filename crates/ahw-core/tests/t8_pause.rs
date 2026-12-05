//! T8: retry with backoff, pause on error, `ahw pause` / `ahw resume`.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use ahw_core::context::{Context, Registration};
use ahw_core::engine::{BlockState, Engine};
use ahw_core::events;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use serde_json::{Map, Value, json};

/// What a `flaky` block saw: one `(job, when)` per try.
#[derive(Default)]
struct Flaky {
    /// Fail this many more tries; `usize::MAX` fails until changed.
    fails_left: AtomicUsize,
    tries: Mutex<Vec<(String, Instant)>>,
    passed: Mutex<Vec<String>>,
}

impl Flaky {
    fn tries_of(&self, job: &str) -> Vec<Instant> {
        let tries = self.tries.lock().unwrap();
        tries
            .iter()
            .filter(|(j, _)| j == job)
            .map(|(_, t)| *t)
            .collect()
    }
}

/// The built-in block types plus `flaky` (text in, text out, fails as told).
fn flaky_ctx(fails: usize) -> (Context, Arc<Flaky>, Vec<Registration>) {
    let state = Arc::new(Flaky::default());
    state.fails_left.store(fails, Ordering::SeqCst);
    let s = Arc::clone(&state);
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
                    if input.config.contains_key("sink") {
                        return Ok(Map::new());
                    }
                    s.tries
                        .lock()
                        .unwrap()
                        .push((input.job.to_owned(), Instant::now()));
                    let left = s.fails_left.load(Ordering::SeqCst);
                    if left > 0 {
                        if left != usize::MAX {
                            s.fails_left.store(left - 1, Ordering::SeqCst);
                        }
                        return Err("planned failure".to_owned());
                    }
                    s.passed.lock().unwrap().push(input.job.to_owned());
                    Ok(input.inputs.clone())
                }),
            },
        )
        .unwrap(),
    );
    (ctx, state, regs)
}

fn text_block(id: &str, kind: &str, config: Value) -> Value {
    json!({ "id": id, "kind": kind, "config": config,
        "inputs": [{ "name": "text", "type": "text" }],
        "outputs": [{ "name": "text", "type": "text" }] })
}

/// `a` (manual_input) → `f` (flaky with `config`) → `d` (a `flaky` sink
/// that records nothing and never fails).
fn chain(config: Value) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1,
        "blocks": [
            { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
            text_block("f", "flaky", config),
            text_block("d", "flaky", json!({ "sink": true })),
        ],
        "wires": [{ "from": "a.text", "to": "f.text" }, { "from": "f.text", "to": "d.text" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

fn queue(wf: &Path, block: &str) -> Vec<String> {
    Queue::open(wf, block).unwrap().jobs().unwrap()
}

fn log(wf: &Path, job: &str) -> String {
    fs::read_to_string(events::log_path(wf, job)).unwrap_or_default()
}

fn ran(wf: &Path, job: &str, kind: &str, block: &str) -> bool {
    log(wf, job)
        .lines()
        .any(|l| l.contains(kind) && l.contains(&format!("\"block\":\"{block}\"")))
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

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

fn ahw(args: &[&str]) {
    let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn t8_01_retry_waits_one_then_two_seconds_and_the_job_passes() {
    let tmp = chain(json!({ "retry": 2 }));
    let wf = tmp.path();
    let (ctx, flaky, _reg) = flaky_ctx(2);
    let engine = Engine::new(wf, ctx).unwrap();
    let job = engine.trigger("f", Some("x"), None).unwrap();
    engine.step().unwrap();

    let tries = flaky.tries_of(&job);
    assert_eq!(tries.len(), 3);
    assert!(tries[1] - tries[0] >= Duration::from_secs(1));
    assert!(tries[2] - tries[1] >= Duration::from_secs(2));
    assert!(ran(wf, &job, "finished", "f"));
    assert!(!log(wf, &job).contains("block_paused"));
    assert_eq!(engine.block_state("f").unwrap(), BlockState::Running);
    assert_eq!(queue(wf, "d"), [job]);
}

#[test]
fn t8_02_out_of_retries_pauses_the_block_with_the_job_at_the_front() {
    let tmp = chain(json!({ "retry": 1 }));
    let wf = tmp.path();
    let (ctx, flaky, _reg) = flaky_ctx(usize::MAX);
    let engine = Engine::new(wf, ctx).unwrap();
    let first = engine.trigger("f", Some("1"), None).unwrap();
    let second = engine.trigger("f", Some("2"), None).unwrap();

    let err = engine.step().unwrap_err().to_string();
    assert!(err.contains("planned failure"), "{err}");
    assert_eq!(flaky.tries_of(&first).len(), 2);
    assert!(matches!(
        engine.block_state("f").unwrap(),
        BlockState::PausedError { error } if error.contains("planned failure")
    ));
    assert!(ran(wf, &first, "block_paused", "f"));
    assert_eq!(queue(wf, "f"), [first.clone(), second]);

    // A paused block is skipped by `step`.
    assert_eq!(engine.step().unwrap(), 0);
    assert_eq!(flaky.tries_of(&first).len(), 2);
}

#[test]
fn t8_03_paused_block_queues_new_jobs_while_upstream_runs_and_downstream_waits() {
    let tmp = chain(json!({}));
    let wf = tmp.path();
    let (ctx, _flaky, _reg) = flaky_ctx(usize::MAX);
    let engine = Engine::new(wf, ctx).unwrap();
    let first = engine.trigger("a", Some("1"), None).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let handle = spawn_engine(engine, &stop);
    wait_until("f to pause", || ran(wf, &first, "block_paused", "f"));

    let probe = Engine::new(wf, Context::new()).unwrap();
    let second = probe.trigger("a", Some("2"), None).unwrap();
    wait_until("a to pass the new job on", || {
        ran(wf, &second, "finished", "a")
    });
    wait_until("the new job to queue at f", || queue(wf, "f").len() == 2);
    thread::sleep(Duration::from_millis(300));

    assert_eq!(queue(wf, "f"), [first.clone(), second.clone()]);
    assert!(!ran(wf, &second, "started", "f"));
    assert!(queue(wf, "d").is_empty());
    assert!(!wf.join("workspaces/d").exists());
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
}

#[test]
fn t8_04_ahw_pause_keeps_the_queue_and_stops_work() {
    let tmp = chain(json!({}));
    let wf = tmp.path();
    let wf_s = wf.to_str().unwrap();
    let (ctx, flaky, _reg) = flaky_ctx(0);
    let engine = Engine::new(wf, ctx).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let handle = spawn_engine(engine, &stop);

    ahw(&["pause", wf_s, "f"]);
    let probe = Engine::new(wf, Context::new()).unwrap();
    assert_eq!(probe.block_state("f").unwrap(), BlockState::PausedManual);
    let jobs: Vec<String> = (0..3)
        .map(|i| probe.trigger("f", Some(&i.to_string()), None).unwrap())
        .collect();
    thread::sleep(Duration::from_millis(500));

    assert_eq!(queue(wf, "f"), jobs);
    assert!(flaky.tries.lock().unwrap().is_empty());
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
}

#[test]
fn t8_05_ahw_resume_after_the_fix_works_the_queue_in_order() {
    let tmp = chain(json!({}));
    let wf = tmp.path();
    let (ctx, flaky, _reg) = flaky_ctx(usize::MAX);
    let engine = Engine::new(wf, ctx).unwrap();
    let jobs: Vec<String> = (0..4)
        .map(|i| engine.trigger("f", Some(&i.to_string()), None).unwrap())
        .collect();
    let stop = Arc::new(AtomicBool::new(false));
    let handle = spawn_engine(engine, &stop);
    wait_until("f to pause", || ran(wf, &jobs[0], "block_paused", "f"));
    assert_eq!(queue(wf, "f"), jobs);

    flaky.fails_left.store(0, Ordering::SeqCst);
    ahw(&["resume", wf.to_str().unwrap(), "f"]);
    wait_until("every job to pass", || {
        flaky.passed.lock().unwrap().len() == 4
    });

    assert_eq!(*flaky.passed.lock().unwrap(), jobs);
    assert!(queue(wf, "f").is_empty());
    let probe = Engine::new(wf, Context::new()).unwrap();
    assert_eq!(probe.block_state("f").unwrap(), BlockState::Running);
    stop.store(true, Ordering::Relaxed);
    handle.join().unwrap();
}

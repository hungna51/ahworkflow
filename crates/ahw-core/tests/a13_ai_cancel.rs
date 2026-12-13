//! A-13 (docs/specs/G4-phong-ai-model/tests.md): cancelling a job that waits for a slow model
//! stops it within 2 seconds as `Cancelled`, not as "Lỗi, tạm dừng"; cancelling while a tool
//! runs leaves no child process.

#[path = "support/ai_rig.rs"]
mod ai_rig;
#[path = "support/fake_model.rs"]
mod fake_model;

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::engine::BlockState;
use ai_rig::{Rig, model, rig};
use fake_model::FakeModel;
use serde_json::json;

fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let started = Instant::now();
    while !ready() {
        assert!(started.elapsed() < Duration::from_secs(10), "never: {what}");
        thread::sleep(Duration::from_millis(50));
    }
}

/// Runs `b` on its own thread, cancels the job once `running` holds; returns how long the
/// cancel took to stop `b`.
fn cancel_when(r: Rig, job: &str, running: impl FnMut() -> bool) -> (Rig, Duration) {
    let engine = Arc::new(r);
    let runner = {
        let engine = Arc::clone(&engine);
        thread::spawn(move || engine.engine.step())
    };
    wait_for("the block to be busy", running);
    thread::sleep(Duration::from_millis(200));
    let at = Instant::now();
    engine.engine.cancel(job).unwrap();
    runner.join().unwrap().unwrap();
    let took = at.elapsed();
    (Arc::into_inner(engine).unwrap(), took)
}

#[test]
fn a13_01_cancel_while_the_model_is_slow_stops_within_2_seconds() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "delay_ms": 8000, "text": "muộn" }] }));
    let r = rig(model(&format!("{}/v1", fake.url), 100_000), json!({}));
    let job = r.start();

    let (r, took) = cancel_when(r, &job, || !fake.requests().is_empty());
    assert!(took < Duration::from_secs(2), "{took:?}");
    let kinds = r.kinds(&job);
    assert!(kinds.contains(&"cancelled".to_owned()), "{kinds:?}");
    assert!(!kinds.contains(&"block_paused".to_owned()), "{kinds:?}");
    assert_eq!(r.engine.block_state("b").unwrap(), BlockState::Running);
}

#[cfg(windows)]
fn alive(pid: &str) -> bool {
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(pid)
}

#[cfg(windows)]
#[test]
fn a13_02_cancel_while_a_tool_runs_leaves_no_child_process() {
    let fake = FakeModel::from_value(json!({ "steps": [
        { "tool": { "name": "hang", "input": {} }, "tokens_in": 5, "tokens_out": 1 },
        { "text": "không tới đây" }
    ] }));
    let r = rig(
        model(&format!("{}/v1", fake.url), 100_000),
        json!({ "tools": ["hang"] }),
    );
    let job = r.start();
    let pid_file = r.wf().join("workspaces/b").join(&job).join("child.pid");

    let (r, took) = cancel_when(r, &job, || pid_file.exists());
    assert!(took < Duration::from_secs(2), "{took:?}");
    let pid = std::fs::read_to_string(&pid_file).unwrap();
    thread::sleep(Duration::from_millis(300));
    assert!(!alive(&pid), "helper {pid} outlived the cancel");
    assert_eq!(fake.requests().len(), 1, "the model is not asked again");
    let kinds = r.kinds(&job);
    assert!(kinds.contains(&"cancelled".to_owned()), "{kinds:?}");
    assert!(!kinds.contains(&"block_paused".to_owned()), "{kinds:?}");
}

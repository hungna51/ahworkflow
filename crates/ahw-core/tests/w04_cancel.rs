//! W-08 to W-11: cancelling jobs (docs/specs/G3-tool-duyet-tay/tests.md).

use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::engine::{BlockState, Engine};
use ahw_core::events::{self, EventKind};
use serde_json::json;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn pipeline(mode: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "p", "kind": "process", "config": { "command": [PLUGIN, mode] },
          "inputs": [{ "name": "text", "type": "text" }], "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "q", "kind": "process", "config": { "command": [PLUGIN, "echo"] },
          "inputs": [{ "name": "text", "type": "text" }], "outputs": [{ "name": "text", "type": "text" }] }
    ], "wires": [{ "from": "a.text", "to": "p.text" }, { "from": "p.text", "to": "q.text" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

fn kinds(dir: &std::path::Path, job: &str) -> Vec<EventKind> {
    events::read(dir, job)
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect()
}

#[test]
fn w04_01_cancel_a_running_job_kills_it_and_does_not_pause_the_block() {
    let tmp = pipeline("hang");
    let engine = Arc::new(Engine::open(tmp.path()).unwrap());
    let job = engine.trigger("a", Some("x"), None).unwrap();
    engine.step().unwrap(); // a -> p queued
    let runner = {
        let engine = Arc::clone(&engine);
        std::thread::spawn(move || engine.step())
    };
    // Wait until the tool is really running.
    let started = Instant::now();
    while !tmp.path().join("workspaces/p").join(&job).exists() {
        assert!(started.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(300));
    let at = Instant::now();
    assert_eq!(engine.cancel(&job).unwrap(), 1);
    runner.join().unwrap().unwrap();
    assert!(at.elapsed() < Duration::from_secs(2), "{:?}", at.elapsed());
    assert_eq!(engine.block_state("p").unwrap(), BlockState::Running);
    let k = kinds(tmp.path(), &job);
    assert!(
        k.iter()
            .any(|e| matches!(e, EventKind::Cancelled { running: true })),
        "{k:?}"
    );
    assert!(!k.iter().any(|e| matches!(e, EventKind::BlockPaused { .. })));
    assert!(
        !tmp.path()
            .join("state/queues/q")
            .read_dir()
            .unwrap()
            .any(|_| true),
        "nothing handed on"
    );
}

#[test]
fn w04_02_cancel_a_queued_job_leaves_the_others_in_order() {
    let tmp = pipeline("echo");
    let engine = Engine::open(tmp.path()).unwrap();
    engine.pause("p").unwrap(); // p keeps its queue, so the three jobs pile up there
    let j: Vec<String> = (0..3)
        .map(|i| engine.trigger("a", Some(&i.to_string()), None).unwrap())
        .collect();
    while engine.step().unwrap() > 0 {}
    assert_eq!(
        fs::read_dir(tmp.path().join("state/queues/p"))
            .unwrap()
            .count(),
        3
    );
    assert_eq!(engine.cancel(&j[1]).unwrap(), 1);
    let left: Vec<String> = {
        let mut names: Vec<String> = fs::read_dir(tmp.path().join("state/queues/p"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(left.len(), 2);
    assert!(
        left[0].contains(&j[0]) && left[1].contains(&j[2]),
        "{left:?}"
    );
    assert!(
        kinds(tmp.path(), &j[1])
            .iter()
            .any(|e| matches!(e, EventKind::Cancelled { running: false }))
    );
}

#[test]
fn w04_03_cancelling_a_parent_cancels_its_children() {
    let tmp = tempfile::tempdir().unwrap();
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/4-split-gather/workflow.json");
    fs::copy(src, tmp.path().join("workflow.json")).unwrap();
    let engine = Engine::open(tmp.path()).unwrap();
    let job = engine
        .trigger("src", Some(r#"["a","b","c"]"#), None)
        .unwrap();
    engine.step().unwrap(); // src -> s
    engine.step().unwrap(); // s fans out into three children queued at `p`
    assert_eq!(
        fs::read_dir(tmp.path().join("state/queues/p"))
            .unwrap()
            .count(),
        3
    );
    assert_eq!(engine.cancel(&job).unwrap(), 3);
    assert_eq!(
        fs::read_dir(tmp.path().join("state/queues/p"))
            .unwrap()
            .count(),
        0
    );
    assert!(
        !tmp.path()
            .join("state/gather/g")
            .join(format!("{job}.json"))
            .exists()
    );
    for n in 1..=3 {
        assert!(
            kinds(tmp.path(), &format!("{job}.{n}"))
                .iter()
                .any(|e| matches!(e, EventKind::Cancelled { .. }))
        );
    }
}

#[test]
fn w04_04_cancel_keeps_workspaces_and_logs_and_unknown_jobs_are_errors() {
    let tmp = pipeline("echo");
    let engine = Engine::open(tmp.path()).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    engine.step().unwrap();
    engine.cancel(&job).unwrap();
    assert!(
        tmp.path().join("workspaces/a").join(&job).exists()
            || tmp.path().join("workspaces/p").join(&job).exists()
    );
    assert!(!events::read(tmp.path(), &job).unwrap().is_empty());
    let err = engine.cancel("nope").unwrap_err().to_string();
    assert!(err.contains("nope"), "{err}");
}

#[cfg(windows)]
fn alive(pid: &str) -> bool {
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(pid)
}

/// W-08: cancelling kills the helper the tool started, and `cancel` is not left
/// waiting on the pipes that helper shares.
#[cfg(windows)]
#[test]
fn w04_05_cancel_kills_the_whole_process_tree() {
    let tmp = pipeline("tree");
    let engine = Arc::new(Engine::open(tmp.path()).unwrap());
    let job = engine.trigger("a", Some("x"), None).unwrap();
    engine.step().unwrap();
    let runner = {
        let engine = Arc::clone(&engine);
        std::thread::spawn(move || engine.step())
    };
    let pid_file = tmp.path().join("workspaces/p").join(&job).join("child.pid");
    let started = Instant::now();
    while !pid_file.exists() {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "tool never started its helper"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(200));
    let pid = fs::read_to_string(&pid_file).unwrap();
    assert!(alive(&pid), "helper should be running before the cancel");
    let at = Instant::now();
    engine.cancel(&job).unwrap();
    runner.join().unwrap().unwrap();
    assert!(at.elapsed() < Duration::from_secs(2), "{:?}", at.elapsed());
    std::thread::sleep(Duration::from_millis(300));
    assert!(!alive(&pid), "helper {pid} outlived the cancel");
}

/// A timeout kills the tree too.
#[cfg(windows)]
#[test]
fn w04_06_timeout_kills_the_whole_process_tree() {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "p", "kind": "process", "config": { "command": [PLUGIN, "tree"], "timeout_s": 1.0 },
          "inputs": [{ "name": "text", "type": "text" }], "outputs": [{ "name": "text", "type": "text" }] }
    ], "wires": [{ "from": "a.text", "to": "p.text" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let engine = Engine::open(tmp.path()).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    let start = Instant::now();
    while engine.step().unwrap_or(0) > 0 {}
    assert!(
        start.elapsed() < Duration::from_secs(4),
        "{:?}",
        start.elapsed()
    );
    let pid =
        fs::read_to_string(tmp.path().join("workspaces/p").join(&job).join("child.pid")).unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(!alive(&pid), "helper {pid} outlived the timeout");
}

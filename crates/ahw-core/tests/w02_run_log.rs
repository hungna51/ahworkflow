//! W-04 to W-07: what a tool run leaves in the job log and `run.log`
//! (docs/specs/G3-tool-duyet-tay/tests.md).

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use ahw_core::engine::{BlockState, Engine};
use ahw_core::events::{self, EventKind};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn workflow(command: &[&str], extra: Value) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let mut cmd = vec![PLUGIN];
    cmd.extend_from_slice(command);
    let mut config = json!({ "command": cmd });
    config
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "p", "kind": "process", "config": config,
          "inputs": [{ "name": "text", "type": "text" }],
          "outputs": [{ "name": "text", "type": "text" }] }
    ], "wires": [{ "from": "a.text", "to": "p.text" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

#[allow(clippy::type_complexity)]
fn tool_runs(dir: &Path, job: &str) -> Vec<(Option<i32>, u64, String, String, String, bool)> {
    events::read(dir, job)
        .unwrap()
        .into_iter()
        .filter_map(|e| match e.kind {
            EventKind::ToolRun {
                exit_code,
                duration_ms,
                outcome,
                stdout,
                stderr,
                truncated,
                ..
            } => Some((exit_code, duration_ms, outcome, stdout, stderr, truncated)),
            _ => None,
        })
        .collect()
}

#[test]
fn w02_01_exit_codes_are_logged_with_outcome_and_duration() {
    for (mode, code, outcome) in [
        (vec!["echo"], 0, "ok"),
        (vec!["exit", "1"], 1, "exit"),
        (vec!["exit", "2"], 2, "exit"),
    ] {
        let tmp = workflow(&mode, json!({}));
        let engine = Engine::open(tmp.path()).unwrap();
        let job = engine.trigger("a", Some("x"), None).unwrap();
        let _ = while_steps(&engine);
        let runs = tool_runs(tmp.path(), &job);
        assert_eq!(runs.len(), 1, "{mode:?}");
        assert_eq!(runs[0].0, Some(code), "{mode:?}");
        assert_eq!(runs[0].2, outcome, "{mode:?}");
        assert!(runs[0].1 < 60_000);
    }
}

fn while_steps(engine: &Engine) -> Result<(), String> {
    while engine.step().map_err(|e| e.to_string())? > 0 {}
    Ok(())
}

#[test]
fn w02_02_retry_two_runs_three_times_then_the_block_pauses() {
    let tmp = workflow(&["exit", "1"], json!({ "retry": 2 }));
    let engine = Engine::open(tmp.path()).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    assert!(while_steps(&engine).is_err());
    assert_eq!(tool_runs(tmp.path(), &job).len(), 3);
    assert!(matches!(
        engine.block_state("p").unwrap(),
        BlockState::PausedError { .. }
    ));
}

#[test]
fn w02_03_streams_are_in_run_log_and_cut_at_one_megabyte_in_the_event() {
    let tmp = workflow(&["noise", "1500000"], json!({}));
    let engine = Engine::open(tmp.path()).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    while_steps(&engine).unwrap();
    let runs = tool_runs(tmp.path(), &job);
    let (_, _, _, _, stderr, truncated) = &runs[0];
    assert!(*truncated);
    assert!(stderr.len() <= 1_048_576 + 200, "{}", stderr.len());
    let log =
        fs::read_to_string(tmp.path().join("workspaces/p").join(&job).join("run.log")).unwrap();
    assert!(
        log.matches('x').count() >= 1_500_000,
        "full text kept in run.log"
    );

    let tmp = workflow(&["exit", "3"], json!({}));
    let engine = Engine::open(tmp.path()).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    let _ = while_steps(&engine);
    let runs = tool_runs(tmp.path(), &job);
    assert!(!runs[0].5);
    assert!(runs[0].4.contains("exiting with 3"));
}

#[test]
fn w02_04_timeout_kills_within_a_second_and_pauses_the_block() {
    let tmp = workflow(&["hang"], json!({ "timeout_s": 0.5 }));
    let engine = Engine::open(tmp.path()).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    let start = Instant::now();
    assert!(while_steps(&engine).is_err());
    assert!(
        start.elapsed() < Duration::from_millis(1500),
        "{:?}",
        start.elapsed()
    );
    let runs = tool_runs(tmp.path(), &job);
    assert_eq!(runs[0].2, "timeout");
    assert!(matches!(
        engine.block_state("p").unwrap(),
        BlockState::PausedError { .. }
    ));
    // The job is back at the front of the queue, not lost.
    assert_eq!(
        fs::read_dir(tmp.path().join("state/queues/p"))
            .unwrap()
            .count(),
        1
    );
}

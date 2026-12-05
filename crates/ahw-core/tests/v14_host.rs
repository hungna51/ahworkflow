//! V14: the engine runs in the background of an application (G2 tests.md,
//! V14-01 to V14-09). Plugin processes are `ahw-test-plugin`; V14-07 starts a
//! real `ahw run`.

use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::engine::{BlockState, Engine};
use ahw_core::events;
use ahw_core::host::{Host, HostError, STOP_GRACE, Status};
use ahw_core::store::Queue;
use serde_json::{Value, json};

const AHW: &str = env!("CARGO_BIN_EXE_ahw");
const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn port(ty: &str) -> Value {
    json!([{ "name": ty, "type": ty }])
}

/// `a` (manual input) -> `p` (the plugin, run as `mode`) -> `q` (echo).
fn chain(mode: &[&str], files_per_job: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let mut p_command = vec![PLUGIN];
    p_command.extend(mode);
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "config": { "files_per_job": files_per_job },
          "outputs": [{ "name": "text", "type": "text" }, { "name": "file", "type": "file" }] },
        { "id": "p", "kind": "process", "inputs": port("text"), "outputs": port("text"),
          "config": { "command": p_command } },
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

fn trigger_one(host: &Host) -> String {
    let jobs = host.trigger("a", Some("x"), &[]).unwrap();
    assert_eq!(jobs.len(), 1);
    jobs.into_iter().next().unwrap()
}

#[test]
fn v14_01_start_runs_a_triggered_job_to_the_end() {
    let tmp = chain(&["echo"], "each");
    let host = Host::open(tmp.path()).unwrap();
    host.start().unwrap();
    assert_eq!(host.status(), Status::Running);
    let job = trigger_one(&host);
    wait_until("the job to reach the end", || {
        finished(tmp.path(), &job, "q")
    });
    host.stop().unwrap();
}

#[test]
fn v14_02_stop_when_idle_takes_under_a_second() {
    let tmp = chain(&["echo"], "each");
    let host = Host::open(tmp.path()).unwrap();
    host.start().unwrap();
    thread::sleep(Duration::from_millis(200));
    let t = Instant::now();
    host.stop().unwrap();
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert_eq!(host.status(), Status::Stopped);
}

#[test]
fn v14_03_stop_waits_for_a_running_job_to_finish() {
    let tmp = chain(&["sleep", "2"], "each");
    let host = Host::open(tmp.path()).unwrap();
    host.start().unwrap();
    let job = trigger_one(&host);
    wait_until("the job to be taken", || {
        !inflight(tmp.path(), "p").is_empty()
    });
    let t = Instant::now();
    host.stop().unwrap();
    assert!(t.elapsed() < STOP_GRACE, "{:?}", t.elapsed());
    assert!(finished(tmp.path(), &job, "p"));
    assert!(inflight(tmp.path(), "p").is_empty());
    assert_eq!(host.status(), Status::Stopped);
}

#[test]
fn v14_04_stop_kills_a_hung_plugin_and_the_job_runs_again_when_reopened() {
    let tmp = chain(&["hang_once"], "each");
    let host = Host::open(tmp.path()).unwrap();
    host.start().unwrap();
    let job = trigger_one(&host);
    wait_until("the job to be taken", || {
        !inflight(tmp.path(), "p").is_empty()
    });
    let t = Instant::now();
    host.stop().unwrap();
    let took = t.elapsed();
    assert!(took >= STOP_GRACE, "{took:?}");
    assert!(took < STOP_GRACE + Duration::from_secs(3), "{took:?}");
    assert_eq!(inflight(tmp.path(), "p"), std::slice::from_ref(&job));
    assert!(!finished(tmp.path(), &job, "p"));
    let engine = Engine::open(tmp.path()).unwrap();
    assert_eq!(engine.block_state("p").unwrap(), BlockState::Running);

    host.start().unwrap();
    wait_until("the job to run again to the end", || {
        finished(tmp.path(), &job, "q")
    });
    host.stop().unwrap();
}

#[test]
fn v14_05_step_only_when_stopped_and_never_hangs() {
    let tmp = chain(&["echo"], "each");
    let host = Host::open(tmp.path()).unwrap();
    host.start().unwrap();
    let t = Instant::now();
    assert!(matches!(host.step(), Err(HostError::Running)));
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    host.stop().unwrap();

    let job = trigger_one(&host);
    assert_eq!(host.step().unwrap(), 1);
    assert!(finished(tmp.path(), &job, "a"));
    assert!(!finished(tmp.path(), &job, "p"));
}

#[test]
fn v14_06_pause_and_resume_set_the_same_block_state_as_ahw() {
    let tmp = chain(&["echo"], "each");
    let host = Host::open(tmp.path()).unwrap();
    let engine = Engine::open(tmp.path()).unwrap();
    for running in [false, true] {
        if running {
            host.start().unwrap();
        }
        host.pause("p").unwrap();
        assert_eq!(engine.block_state("p").unwrap(), BlockState::PausedManual);
        let ahw = Command::new(AHW)
            .args(["pause", tmp.path().to_str().unwrap(), "q"])
            .output()
            .unwrap();
        assert!(ahw.status.success());
        assert_eq!(
            engine.block_state("q").unwrap(),
            engine.block_state("p").unwrap()
        );
        host.resume("p").unwrap();
        host.resume("q").unwrap();
        assert_eq!(engine.block_state("p").unwrap(), BlockState::Running);
        assert!(host.pause("nope").is_err());
        host.stop().unwrap();
    }
}

/// An `ahw run` that is killed when dropped.
struct Run(Child);

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn v14_07_lock_held_by_ahw_run_is_reported_and_noticed_again_when_it_exits() {
    let tmp = chain(&["echo"], "each");
    let host = Host::open(tmp.path()).unwrap();
    let run = Run(Command::new(AHW)
        .args(["run", tmp.path().to_str().unwrap()])
        .stdout(Stdio::null())
        .spawn()
        .unwrap());
    wait_until("the lock to be held elsewhere", || {
        host.status() == Status::LockedElsewhere
    });
    assert!(matches!(host.start(), Err(HostError::LockedElsewhere)));
    assert!(matches!(host.step(), Err(HostError::LockedElsewhere)));
    drop(run);
    wait_until("the lock to be seen free", || {
        host.status() == Status::Stopped
    });
    host.start().unwrap();
    host.stop().unwrap();
}

#[test]
fn v14_08_trigger_makes_jobs_by_files_per_job() {
    let files: Vec<_> = (1..=3)
        .map(|n| {
            let tmp = tempfile::NamedTempFile::new().unwrap();
            fs::write(tmp.path(), n.to_string()).unwrap();
            tmp
        })
        .collect();
    let paths: Vec<&Path> = files.iter().map(|f| f.path()).collect();
    for (per_job, jobs) in [("each", 3), ("all", 1)] {
        let tmp = chain(&["echo"], per_job);
        let host = Host::open(tmp.path()).unwrap();
        assert_eq!(host.trigger("a", Some("x"), &paths).unwrap().len(), jobs);
        assert_eq!(
            Queue::open(tmp.path(), "a").unwrap().jobs().unwrap().len(),
            jobs
        );
    }
}

#[test]
fn v14_09_other_calls_answer_while_a_job_runs_in_the_background() {
    let tmp = chain(&["sleep", "2"], "each");
    let host = Host::open(tmp.path()).unwrap();
    host.start().unwrap();
    let job = trigger_one(&host);
    wait_until("the job to be taken", || {
        !inflight(tmp.path(), "p").is_empty()
    });

    let t2 = Instant::now();
    assert_eq!(host.status(), Status::Running);
    host.pause("q").unwrap();
    host.resume("q").unwrap();
    trigger_one(&host);
    assert!(t2.elapsed() < Duration::from_secs(1), "{:?}", t2.elapsed());
    assert!(!finished(tmp.path(), &job, "p"), "the job should still run");
    host.stop().unwrap();
}

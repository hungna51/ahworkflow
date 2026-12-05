//! T9: recovery after the engine is killed.
//! T9-01 and T9-03 kill a real `ahw run`; T9-02 lays out on disk what a kill
//! between `done.json` and the end of delivery leaves, since no timing hits
//! that window reliably.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::engine::{BlockState, Engine};
use ahw_core::events;
use ahw_core::store::{Queue, copy_into};
use serde_json::{Value, json};

const AHW: &str = env!("CARGO_BIN_EXE_ahw");
const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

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

/// `a` (manual_input) → `p` (fails once per job, then echoes after a 1s
/// retry wait) → `q` (echoes). A kill during that wait leaves the job
/// inflight at `p` with no `done.json`.
fn chain() -> tempfile::TempDir {
    let port = json!([{ "name": "text", "type": "text" }]);
    workflow(
        vec![
            json!({ "id": "a", "kind": "manual_input", "outputs": port }),
            json!({ "id": "p", "kind": "process", "inputs": port, "outputs": port,
                "config": { "command": [PLUGIN, "fail", "1"], "retry": 1 } }),
            json!({ "id": "q", "kind": "process", "inputs": port, "outputs": port,
                "config": { "command": [PLUGIN] } }),
        ],
        &[("a.text", "p.text"), ("p.text", "q.text")],
    )
}

fn ws(wf: &Path, block: &str, job: &str) -> PathBuf {
    wf.join("workspaces").join(block).join(job)
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// How many times `block` logged `kind` for `job`.
fn count(wf: &Path, job: &str, block: &str, kind: &str) -> usize {
    let log = fs::read_to_string(events::log_path(wf, job)).unwrap_or_default();
    log.lines()
        .filter(|l| {
            l.contains(&format!("\"kind\":\"{kind}\""))
                && l.contains(&format!("\"block\":\"{block}\""))
        })
        .count()
}

fn ahw(args: &[&str]) {
    let out = Command::new(AHW).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `ahw run` that is killed when dropped, like a crash.
struct Run(Child);

impl Run {
    fn start(wf: &Path) -> Self {
        let child = Command::new(AHW)
            .args(["run", path(wf)])
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        Self(child)
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn inflight(wf: &Path, block: &str) -> Vec<String> {
    Queue::open(wf, block).unwrap().inflight().unwrap()
}

fn queued(wf: &Path, block: &str) -> Vec<String> {
    Queue::open(wf, block).unwrap().jobs().unwrap()
}

#[test]
fn t9_01_job_inflight_without_done_runs_again_at_the_same_block() {
    let tmp = chain();
    let wf = tmp.path();
    let job = Engine::open(wf)
        .unwrap()
        .trigger("a", Some("x"), None)
        .unwrap();
    let run = Run::start(wf);
    wait_until("p to fail once", || {
        ws(wf, "p", &job).join(".ahw-test-plugin-attempts").exists()
    });
    drop(run);
    assert_eq!(inflight(wf, "p"), std::slice::from_ref(&job));
    assert!(!ws(wf, "p", &job).join("done.json").exists());

    let _run = Run::start(wf);
    wait_until("q to finish", || count(wf, &job, "q", "finished") == 1);
    assert_eq!(count(wf, &job, "a", "started"), 1, "a ran again");
    assert_eq!(count(wf, &job, "p", "started"), 2, "p did not run again");
    assert_eq!(count(wf, &job, "p", "finished"), 1);
}

/// `a` (manual_input) copies its file to `b` and moves it to `c`; both
/// write it to their own folder. `a` is left inflight with `done.json` and
/// its output already copied to `b`; `b_done` says whether `b` also ran it.
fn killed_mid_delivery(b_done: bool) -> (tempfile::TempDir, String) {
    let tmp = tempfile::tempdir().unwrap();
    let sink = |id: &str| {
        json!({ "id": id, "kind": "write_files",
            "config": { "dir": path(&tmp.path().join(format!("{id}_out"))) },
            "inputs": [{ "name": "in", "type": "file" }] })
    };
    let blocks = json!([
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "file", "type": "file" }] },
        sink("b"),
        sink("c"),
    ]);
    let wf = json!({ "schema_version": 1, "blocks": blocks, "wires": [
        { "from": "a.file", "to": "b.in" }, { "from": "a.file", "to": "c.in" }] });
    let dir = tmp.path();
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
    let data = dir.join("data.txt");
    fs::write(&data, "payload").unwrap();
    let job = Engine::open(dir)
        .unwrap()
        .trigger("a", None, Some(&data))
        .unwrap();

    let a = Queue::open(dir, "a").unwrap();
    a.take().unwrap().unwrap();
    let out = ws(dir, "a", &job).join("out/file");
    copy_into(&data, &out).unwrap();
    fs::write(ws(dir, "a", &job).join("done.json"), "{}").unwrap();
    copy_into(&out, &ws(dir, "b", &job).join("in/in")).unwrap();
    if b_done {
        copy_into(&data, &dir.join("b_out")).unwrap();
        fs::write(ws(dir, "b", &job).join("done.json"), "{}").unwrap();
    } else {
        Queue::open(dir, "b").unwrap().push(&job, b"{}").unwrap();
    }
    (tmp, job)
}

fn files(dir: &Path) -> Vec<String> {
    fs::read_dir(dir)
        .map(|d| {
            d.map(|e| fs::read_to_string(e.unwrap().path()).unwrap())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn t9_02_job_with_done_is_only_delivered_and_each_block_gets_one_copy() {
    for b_done in [false, true] {
        let (tmp, job) = killed_mid_delivery(b_done);
        let wf = tmp.path();
        let run = Run::start(wf);
        wait_until("c to finish", || count(wf, &job, "c", "finished") == 1);
        wait_until("a to be delivered", || inflight(wf, "a").is_empty());
        if !b_done {
            wait_until("b to finish", || count(wf, &job, "b", "finished") == 1);
        }
        drop(run);

        assert_eq!(count(wf, &job, "a", "started"), 0, "a ran again");
        assert_eq!(count(wf, &job, "b", "started"), usize::from(!b_done));
        assert_eq!(count(wf, &job, "c", "started"), 1);
        assert_eq!(files(&wf.join("b_out")), ["payload"]);
        assert_eq!(files(&wf.join("c_out")), ["payload"]);
        assert!(queued(wf, "b").is_empty() && inflight(wf, "b").is_empty());
    }
}

#[test]
fn t9_03_pause_and_queue_order_survive_a_kill() {
    let tmp = chain();
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let jobs: Vec<String> = (0..3)
        .map(|i| engine.trigger("a", Some(&i.to_string()), None).unwrap())
        .collect();
    ahw(&["pause", path(wf), "q"]);
    let run = Run::start(wf);
    wait_until("p to fail on the first job with two queued behind", || {
        ws(wf, "p", &jobs[0])
            .join(".ahw-test-plugin-attempts")
            .exists()
            && queued(wf, "p").len() == 2
    });
    drop(run);
    assert_eq!(inflight(wf, "p"), jobs[..1]);
    assert_eq!(queued(wf, "p"), jobs[1..]);

    let _run = Run::start(wf);
    wait_until("all three to queue at the paused q", || {
        queued(wf, "q").len() == 3
    });
    assert_eq!(queued(wf, "q"), jobs, "queue order changed");
    assert_eq!(engine.block_state("q").unwrap(), BlockState::PausedManual);
    for job in &jobs {
        assert_eq!(count(wf, job, "q", "started"), 0);
    }
}

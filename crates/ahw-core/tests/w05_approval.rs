//! W-12 to W-18: the `approval` block (docs/specs/G3-tool-duyet-tay/tests.md).

use std::fs;
use std::path::Path;
use std::sync::Arc;

use ahw_core::engine::{Actor, BlockState, Engine};
use ahw_core::events::{self, EventKind};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn echo(id: &str) -> Value {
    json!({ "id": id, "kind": "process", "config": { "command": [PLUGIN, "echo"] },
        "inputs": [{ "name": "in", "type": "json" }], "outputs": [{ "name": "in", "type": "json" }] })
}

/// `src` -> `ap` (approval) -> `yes` / `no`; `side` is a path that never waits.
fn workflow() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "src", "kind": "manual_input", "outputs": [{ "name": "text", "type": "json" }] },
        { "id": "ap", "kind": "approval", "inputs": [{ "name": "in", "type": "json" }],
          "outputs": [{ "name": "approved", "type": "json" }, { "name": "rejected", "type": "json" }] },
        echo("yes"), echo("no"),
        { "id": "src2", "kind": "manual_input", "outputs": [{ "name": "text", "type": "json" }] },
        echo("side")
    ], "wires": [
        { "from": "src.text", "to": "ap.in" },
        { "from": "ap.approved", "to": "yes.in" },
        { "from": "ap.rejected", "to": "no.in" },
        { "from": "src2.text", "to": "side.in" }
    ] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

fn drain(e: &Engine) {
    while e.step().unwrap() > 0 {}
}

fn kinds(dir: &Path, job: &str) -> Vec<EventKind> {
    events::read(dir, job)
        .unwrap()
        .into_iter()
        .map(|e| e.kind)
        .collect()
}

fn out(dir: &Path, block: &str, job: &str, port: &str) -> Value {
    let p = dir
        .join("workspaces")
        .join(block)
        .join(job)
        .join("out")
        .join(port)
        .join("value.json");
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}

#[test]
fn w05_01_approval_is_registered_like_any_block_with_two_outputs() {
    let tmp = workflow();
    Engine::open(tmp.path()).unwrap(); // validate: approved/rejected are json outputs
    let ctx = ahw_core::context::Context::new();
    let _regs = ahw_core::registry::register_approval(&ctx).unwrap();
    let ty = ahw_core::registry::get(&ctx, "approval").unwrap();
    let names =
        |ps: &[ahw_core::registry::Port]| ps.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&ty.inputs), ["in"]);
    assert_eq!(names(&ty.outputs), ["approved", "rejected"]);
}

#[test]
fn w05_02_a_job_waits_at_the_block_and_others_pass() {
    let tmp = workflow();
    let e = Engine::open(tmp.path()).unwrap();
    let j1 = e.trigger("src", Some("one"), None).unwrap();
    let j2 = e.trigger("src", Some("two"), None).unwrap();
    let side = e.trigger("src2", Some("free"), None).unwrap();
    drain(&e);
    assert!(
        kinds(tmp.path(), &j1)
            .iter()
            .any(|k| matches!(k, EventKind::AwaitingApproval { .. }))
    );
    assert_eq!(e.block_state("ap").unwrap(), BlockState::Running);
    let pending: Vec<_> = e.pending().unwrap().into_iter().map(|p| p.job).collect();
    assert_eq!(pending.len(), 2);
    assert!(pending.contains(&j1) && pending.contains(&j2));
    // The job on the other path went all the way through.
    assert_eq!(out(tmp.path(), "side", &side, "in"), json!("free"));
    // Nothing reached the branches.
    assert!(
        !tmp.path().join("workspaces/yes").exists() && !tmp.path().join("workspaces/no").exists()
    );
}

#[test]
fn w05_03_approve_sends_the_data_out_of_approved() {
    let tmp = workflow();
    let e = Engine::open(tmp.path()).unwrap();
    let job = e.trigger("src", Some("hello"), None).unwrap();
    drain(&e);
    e.approve("ap", &job, Actor::User).unwrap();
    drain(&e);
    assert_eq!(out(tmp.path(), "yes", &job, "in"), json!("hello"));
    assert!(
        !tmp.path()
            .join("workspaces/no")
            .join(&job)
            .join("in/in")
            .exists()
    );
    let k = kinds(tmp.path(), &job);
    assert!(
        k.contains(&EventKind::Approved {
            by: "user".to_owned()
        }),
        "{k:?}"
    );
    assert!(e.pending().unwrap().is_empty());
}

#[test]
fn w05_04_reject_sends_the_data_out_of_rejected_with_the_reason() {
    let tmp = workflow();
    let e = Engine::open(tmp.path()).unwrap();
    let a = e.trigger("src", Some("a"), None).unwrap();
    let b = e.trigger("src", Some("b"), None).unwrap();
    drain(&e);
    e.reject("ap", &a, Actor::User, Some("sai kích thước"))
        .unwrap();
    e.reject("ap", &b, Actor::Assistant, None).unwrap();
    drain(&e);
    assert_eq!(out(tmp.path(), "no", &a, "in"), json!("a"));
    let reason = fs::read_to_string(
        tmp.path()
            // The rejected output moved on to `no`, reason file included.
            .join("workspaces/no")
            .join(&a)
            .join("in/in/reason.json"),
    )
    .unwrap();
    assert!(reason.contains("sai kích thước"));
    assert!(kinds(tmp.path(), &a).contains(&EventKind::Rejected {
        by: "user".to_owned(),
        reason: "sai kích thước".to_owned()
    }));
    assert!(kinds(tmp.path(), &b).contains(&EventKind::Rejected {
        by: "assistant".to_owned(),
        reason: String::new()
    }));
}

#[test]
fn w05_05_waiting_jobs_survive_a_restart_and_the_block_does_not_run_again() {
    let tmp = workflow();
    {
        let e = Engine::open(tmp.path()).unwrap();
        for i in 0..3 {
            e.trigger("src", Some(&i.to_string()), None).unwrap();
        }
        drain(&e);
        assert_eq!(e.pending().unwrap().len(), 3);
    } // "kill": the first engine is gone, only files remain
    let e = Engine::open(tmp.path()).unwrap();
    drain(&e); // `step` recovers first; waiting jobs must stay waiting
    let pending = e.pending().unwrap();
    assert_eq!(pending.len(), 3);
    for p in &pending {
        let awaiting = kinds(tmp.path(), &p.job)
            .iter()
            .filter(|k| matches!(k, EventKind::AwaitingApproval { .. }))
            .count();
        assert_eq!(awaiting, 1, "{} parked twice", p.job);
    }
    e.approve("ap", &pending[0].job, Actor::User).unwrap();
    drain(&e);
    assert_eq!(e.pending().unwrap().len(), 2);
}

#[test]
fn w05_06_a_second_decision_is_refused_and_a_race_has_one_winner() {
    let tmp = workflow();
    let e = Arc::new(Engine::open(tmp.path()).unwrap());
    let job = e.trigger("src", Some("x"), None).unwrap();
    drain(&e);
    e.approve("ap", &job, Actor::User).unwrap();
    let err = e.approve("ap", &job, Actor::User).unwrap_err().to_string();
    assert!(err.contains("not waiting"), "{err}");
    assert!(e.reject("ap", &job, Actor::User, None).is_err());

    let job = e.trigger("src", Some("y"), None).unwrap();
    drain(&e);
    let wins: usize = (0..2)
        .map(|i| {
            let (e, job) = (Arc::clone(&e), job.clone());
            std::thread::spawn(move || {
                if i == 0 {
                    e.approve("ap", &job, Actor::User)
                } else {
                    e.reject("ap", &job, Actor::User, None)
                }
                .is_ok()
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| usize::from(h.join().unwrap()))
        .sum();
    assert_eq!(wins, 1);
}

#[test]
fn w05_07_cancel_works_on_a_waiting_job() {
    let tmp = workflow();
    let e = Engine::open(tmp.path()).unwrap();
    let job = e.trigger("src", Some("x"), None).unwrap();
    drain(&e);
    assert_eq!(e.cancel(&job).unwrap(), 1);
    assert!(e.pending().unwrap().is_empty());
    assert!(
        kinds(tmp.path(), &job)
            .iter()
            .any(|k| matches!(k, EventKind::Cancelled { .. }))
    );
    assert!(e.approve("ap", &job, Actor::User).is_err());
}

/// The real "Chạy luồng" path (`Engine::run`), not `step`: a job must park at
/// the approval block instead of running it, and the block must stay Running.
#[test]
fn w05_09_continuous_run_parks_the_job_instead_of_failing_the_block() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    let tmp = workflow();
    let e = Engine::open(tmp.path()).unwrap();
    let job = e.trigger("src", Some("live"), None).unwrap();
    let e = Arc::new(e);
    let stop = Arc::new(AtomicBool::new(false));
    let handle = {
        let (e, stop) = (Arc::clone(&e), Arc::clone(&stop));
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .unwrap();
            rt.block_on(e.run(stop)).unwrap();
        })
    };
    let end = Instant::now() + Duration::from_secs(20);
    while e.pending().unwrap().is_empty() {
        assert!(Instant::now() < end, "the job never reached the approval");
        std::thread::sleep(Duration::from_millis(20));
    }
    // Let a few polls pass: a wrong run would pause the block by now.
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(e.block_state("ap").unwrap(), BlockState::Running);
    assert_eq!(e.pending().unwrap()[0].job, job);
    e.approve("ap", &job, Actor::User).unwrap();
    let done = tmp
        .path()
        .join("workspaces/yes")
        .join(&job)
        .join("done.json");
    while !done.exists() {
        assert!(Instant::now() < end, "the approved job never went on");
        std::thread::sleep(Duration::from_millis(20));
    }
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap();
}

/// The engine starts while a person decides: what it finds unfinished then is that decision
/// at work, not what a crash left.
#[test]
fn w05_10_decisions_made_while_the_engine_starts_all_count() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    let tmp = workflow();
    let e = Arc::new(Engine::open(tmp.path()).unwrap());
    let jobs: Vec<_> = (0..40)
        .map(|i| e.trigger("src", Some(&i.to_string()), None).unwrap())
        .collect();
    drain(&e);
    assert_eq!(e.pending().unwrap().len(), jobs.len());
    let stop = Arc::new(AtomicBool::new(false));
    let handle = {
        let (e, stop) = (Arc::clone(&e), Arc::clone(&stop));
        std::thread::spawn(move || {
            tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .unwrap()
                .block_on(e.run(stop))
        })
    };
    for job in &jobs {
        e.approve("ap", job, Actor::User).unwrap();
    }
    let end = Instant::now() + Duration::from_secs(20);
    let done = |job: &String| {
        tmp.path()
            .join("workspaces/yes")
            .join(job)
            .join("done.json")
            .exists()
    };
    while !jobs.iter().all(done) && !handle.is_finished() {
        assert!(Instant::now() < end, "an approved job never went on");
        std::thread::sleep(Duration::from_millis(20));
    }
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap().unwrap();
    assert!(jobs.iter().all(done) && e.pending().unwrap().is_empty());
    for job in &jobs {
        let n = kinds(tmp.path(), job)
            .iter()
            .filter(|k| matches!(k, EventKind::Approved { .. }))
            .count();
        assert_eq!(n, 1, "{job}");
    }
}

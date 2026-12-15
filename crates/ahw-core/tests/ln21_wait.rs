//! G7 L3, LN-21, LN-22 and LN-26: a job waits at a wait block until the listener resumes it (spec items 16, 17, 19, 21, 45).

use serde_json::{Value, json};
use std::fs;

use ahw_core::engine::BlockState;
use ahw_core::events::EventKind;

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, wait_until};

fn resume(key: &str, rest: Value) -> Value {
    let mut line = json!({ "key": key });
    line.as_object_mut()
        .unwrap()
        .extend(rest.as_object().cloned().unwrap());
    json!({ "send": { "resume": line } })
}

fn ready() -> Value {
    json!({ "expect": "ready" })
}

fn at_wait_block() -> ListenRig {
    let rig = ListenRig::through(&[], "ln-cho", json!({}));
    rig.host.start().unwrap();
    rig
}

/// The value `y` got for `job`.
fn at_y(rig: &ListenRig, job: &str) -> Value {
    let file = rig
        .wf()
        .join("workspaces/y")
        .join(job)
        .join("in/in/value.json");
    serde_json::from_slice(&fs::read(file).unwrap()).unwrap()
}

#[test]
fn ln_21_jobs_at_a_wait_block_park_and_the_listener_is_told() {
    let rig = at_wait_block();
    let first = rig.park("mot");
    // The first job still waits: a parked job takes no place at the block.
    let second = rig.park("hai");
    rig.wait_count("wait", 2);
    let waits: Vec<Value> = rig
        .received()
        .into_iter()
        .filter_map(|l| l.get("wait").cloned())
        .collect();
    assert_eq!(
        waits[0],
        json!({ "key": first, "block": "m", "job": first, "inputs": { "in": "mot" } })
    );
    assert_eq!(waits[1]["key"], second.as_str());
    assert!(
        rig.kinds(&first)
            .iter()
            .any(|k| matches!(k, EventKind::AwaitingPlugin { .. }))
    );
    assert!(
        !rig.kinds(&first)
            .iter()
            .any(|k| matches!(k, EventKind::ToolRun { .. })),
        "no command runs at a wait block"
    );
    assert!(
        rig.host.pending().unwrap().is_empty(),
        "not a job waiting for approval"
    );
}

#[test]
fn ln_22_resume_with_outputs_hands_them_on() {
    let mut rig = at_wait_block();
    let job = rig.park("x");
    rig.relisten(&[
        ready(),
        resume(&job, json!({ "outputs": { "out": { "tra_loi": "ok" } } })),
    ]);
    wait_until("y to finish the job", || rig.done("y", &job));
    assert_eq!(at_y(&rig, &job), json!({ "tra_loi": "ok" }));
    assert!(
        rig.kinds(&job)
            .iter()
            .any(|k| matches!(k, EventKind::Resumed { rerun: false }))
    );
    assert!(!rig.parked("m", &job));
}

#[test]
fn ln_22_resume_with_an_error_fails_the_job_at_the_wait_block() {
    let mut rig = at_wait_block();
    let job = rig.park("x");
    rig.relisten(&[
        ready(),
        resume(&job, json!({ "error": "plugin noi khong" })),
    ]);
    wait_until("the wait block to pause", || {
        rig.state("m") != BlockState::Running
    });
    let error = "plugin noi khong".to_owned();
    assert_eq!(rig.state("m"), BlockState::PausedError { error });
    assert!(rig.jobs_at("y").is_empty(), "not handed on");
}

#[test]
fn ln_22_resume_with_an_undeclared_output_fails_the_job_at_the_wait_block() {
    let mut rig = at_wait_block();
    let job = rig.park("x");
    rig.relisten(&[ready(), resume(&job, json!({ "outputs": { "la": 1 } }))]);
    wait_until("the wait block to pause", || {
        rig.state("m") != BlockState::Running
    });
    assert!(matches!(rig.state("m"), BlockState::PausedError { .. }));
    assert!(rig.jobs_at("y").is_empty(), "not handed on");
}

#[test]
fn ln_22_two_resumes_for_one_key_resume_the_job_once() {
    let mut rig = at_wait_block();
    let job = rig.park("x");
    let again = || resume(&job, json!({ "outputs": { "out": 1 } }));
    rig.relisten(&[ready(), again(), again()]);
    wait_until("y to finish the job", || rig.done("y", &job));
    wait_until("the second resume to be noted", || {
        rig.log().contains("ignored a resume")
    });
    let resumed = rig
        .kinds(&job)
        .into_iter()
        .filter(|k| matches!(k, EventKind::Resumed { .. }));
    assert_eq!(resumed.count(), 1);
    let started_at_y = (ahw_core::events::read(&rig.wf(), &job).unwrap().into_iter())
        .filter(|e| e.block == "y" && e.kind == EventKind::Started);
    assert_eq!(started_at_y.count(), 1);
}

#[test]
fn ln_26_a_resume_for_a_key_nobody_waits_under_changes_nothing() {
    let script = [
        ready(),
        json!({ "expect": "wait" }),
        resume("khong-co", json!({ "outputs": {} })),
    ];
    let rig = ListenRig::through(&script, "ln-cho", json!({}));
    rig.host.start().unwrap();
    let job = rig.park("x");
    wait_until("the resume to be noted", || {
        rig.log().contains("ignored a resume for `khong-co`")
    });
    assert!(rig.parked("m", &job), "the waiting job still waits");
    assert_eq!(rig.state("m"), BlockState::Running);
    assert_eq!(rig.host.status(), ahw_core::host::Status::Running);
}

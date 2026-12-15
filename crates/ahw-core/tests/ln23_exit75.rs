//! G7 L3, LN-23: an ordinary block of the plugin asks to wait with exit code 75 (spec items 18, 46).

use serde_json::{Value, json};
use std::fs;

use ahw_core::engine::BlockState;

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

/// `a` feeds `m`, an ordinary block of the plugin that runs `ahw-test-plugin <mode>` with
/// two retries, which feeds `y`.
fn asking(mode: &[&str]) -> ListenRig {
    let mut command = vec![rig::TEST_PLUGIN];
    command.extend(mode);
    let rig = ListenRig::through(&[], "ln-thuong", json!({ "command": command, "retry": 2 }));
    rig.host.start().unwrap();
    rig
}

/// How many times the command of `m` ran for `job`.
fn runs(rig: &ListenRig, job: &str) -> String {
    let ws = rig.wf().join("workspaces/m").join(job);
    fs::read_to_string(ws.join(".ahw-test-plugin-attempts")).unwrap_or_default()
}

#[test]
fn ln_23_exit_75_parks_the_job_and_one_resume_reruns_every_job_under_the_key() {
    let mut rig = asking(&["wait75", "k1", "1"]);
    let first = rig.park("mot");
    let second = rig.park("hai");
    rig.wait_count("wait", 2);
    let wait = rig
        .received()
        .into_iter()
        .find_map(|l| l.get("wait").cloned())
        .unwrap();
    assert_eq!(wait["key"], "k1");
    assert_eq!(wait["job"], first.as_str());
    assert_eq!(
        rig.state("m"),
        BlockState::Running,
        "asking to wait is not a failure"
    );
    assert_eq!(runs(&rig, &first), "1", "and takes no retry");

    rig.relisten(&[ready(), resume("k1", json!({}))]);
    wait_until("y to finish both jobs", || {
        rig.done("y", &first) && rig.done("y", &second)
    });
    assert_eq!(
        (runs(&rig, &first), runs(&rig, &second)),
        ("2".to_owned(), "2".to_owned())
    );
    let value = fs::read(
        rig.wf()
            .join("workspaces/y")
            .join(&first)
            .join("in/in/value.json"),
    );
    assert_eq!(
        value.unwrap(),
        b"\"mot\"",
        "run again from the start with the same input"
    );
}

#[test]
fn ln_23_a_rerun_that_exits_75_again_parks_again() {
    let mut rig = asking(&["wait75", "k1"]);
    let job = rig.park("x");
    rig.relisten(&[ready(), resume("k1", json!({}))]);
    wait_until("the second run", || runs(&rig, &job) == "2");
    wait_until("the job to park again", || rig.parked("m", &job));
    assert_eq!(rig.state("m"), BlockState::Running);
    assert!(rig.jobs_at("y").is_empty());
}

#[test]
fn ln_23_exit_75_without_the_wait_reply_is_an_ordinary_failure() {
    let rig = asking(&["exit", "75"]);
    let job = rig.host.trigger("a", Some("x"), &[]).unwrap().remove(0);
    wait_until("m to pause", || {
        matches!(rig.state("m"), BlockState::PausedError { .. })
    });
    assert!(!rig.parked("m", &job));
}

#[test]
fn ln_23_a_builtin_process_block_that_exits_75_fails() {
    let port = |name: &str| json!([{ "name": name, "type": "json" }]);
    let blocks = json!([
        { "id": "n1", "kind": "ln-nguon" },
        { "id": "a", "kind": "manual_input", "outputs": port("text") },
        { "id": "p", "kind": "process", "inputs": port("in"), "outputs": port("in"),
          "config": { "command": [rig::TEST_PLUGIN, "wait75", "k1"] } },
    ]);
    let wires = json!([{ "from": "a.text", "to": "p.in" }]);
    let rig = ListenRig::wired(&rig::listen_toml(&rig::scripted()), &[], blocks, wires);
    rig.host.start().unwrap();
    let job = rig.host.trigger("a", Some("x"), &[]).unwrap().remove(0);
    wait_until("p to pause", || {
        matches!(rig.state("p"), BlockState::PausedError { .. })
    });
    assert!(!rig.parked("p", &job));
    assert_eq!(rig.count("wait"), 0);
}

//! G7 L2, LN-16 and LN-17: `done` when a job from a `job` line has ended (spec items 14, 43, 44, 52).

use ahw_core::engine::BlockState;
use serde_json::{Value, json};

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, listen_toml, scripted, wait_until};

fn job(key: &str, outputs: Value) -> Value {
    json!({ "send": { "job": { "block": "n1", "key": key, "outputs": outputs } } })
}

fn expect(kind: &str) -> Value {
    json!({ "expect": kind })
}

fn one_job() -> [Value; 3] {
    [
        expect("ready"),
        job("k1", json!({ "don": [1, 2, 3] })),
        expect("ack"),
    ]
}

#[test]
fn ln_16_done_follows_a_job_that_ran_to_the_end() {
    let rig = ListenRig::sourced(&one_job(), &["echo"]);
    rig.host.start().unwrap();
    rig.wait_count("done", 1);
    assert!(rig.received().contains(&json!({ "done": "k1" })));
}

#[test]
fn ln_16_done_follows_a_failed_job_once_it_is_cancelled() {
    let rig = ListenRig::sourced(&one_job(), &["exit", "1"]);
    rig.host.start().unwrap();
    wait_until("x to pause on the failed job", || {
        matches!(rig.state("x"), BlockState::PausedError { .. })
    });
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert_eq!(rig.count("done"), 0, "a failed job is not finished");
    let job = rig.jobs_at("n1").remove(0);
    rig.host.cancel(&job).unwrap();
    rig.wait_count("done", 1);
}

#[test]
fn ln_16_done_waits_for_every_child_job_of_a_split() {
    let json_port = |name: &str| json!([{ "name": name, "type": "json" }]);
    let blocks = json!([
        { "id": "n1", "kind": "ln-nguon", "outputs": json_port("don") },
        { "id": "s", "kind": "split", "inputs": json_port("in"), "outputs": json_port("item") },
        { "id": "y", "kind": "process", "config": { "command": [rig::TEST_PLUGIN, "echo"] },
          "inputs": json_port("in"), "outputs": json_port("in") },
    ]);
    let wires = json!([{ "from": "n1.don", "to": "s.in" }, { "from": "s.item", "to": "y.in" }]);
    let rig = ListenRig::wired(&listen_toml(&scripted()), &one_job(), blocks, wires);
    rig.host.pause("y").unwrap();
    rig.host.start().unwrap();
    wait_until("three child jobs at y", || rig.jobs_at("y").len() == 3);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert_eq!(rig.count("done"), 0, "the children have not run yet");
    rig.host.resume("y").unwrap();
    rig.wait_count("done", 1);
    assert!(
        rig.jobs_at("y").iter().all(|j| rig.done("y", j)),
        "after all three"
    );
}

#[test]
fn ln_16_no_done_for_a_job_made_by_a_trigger() {
    let blocks = json!([
        { "id": "n1", "kind": "ln-nguon" },
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
    ]);
    let rig = ListenRig::new(&listen_toml(&scripted()), &[], blocks);
    rig.host.start().unwrap();
    let job = rig.host.trigger("a", Some("x"), &[]).unwrap().remove(0);
    wait_until("a to finish", || rig.done("a", &job));
    std::thread::sleep(std::time::Duration::from_millis(1500));
    assert_eq!(rig.count("done"), 0);
}

#[test]
fn ln_17_a_job_that_ended_while_the_listener_was_down_is_reported_before_ready() {
    let mut rig = ListenRig::sourced(&one_job(), &["echo"]);
    rig.host.pause("x").unwrap();
    rig.host.start().unwrap();
    rig.wait_count("ack", 1);
    let job = rig.jobs_at("n1").remove(0);
    wait_until("the job to reach x", || {
        rig.wf().join("workspaces/x").join(&job).exists()
    });

    // The plugin is switched off: its listener stops, and the job ends meanwhile.
    let pid = rig.pid(1);
    rig.plugin.clear();
    wait_until("the listener to stop", || !rig::alive(pid));
    rig.host.resume("x").unwrap();
    wait_until("x to finish the job", || rig.done("x", &job));
    assert_eq!(rig.count("done"), 0);

    let before = rig.received().len();
    rig.script(&[]);
    rig.load();
    rig.pid(2);
    let got = rig.wait_received(before + 3).split_off(before);
    assert!(got[0].get("blocks").is_some(), "{got:?}");
    assert_eq!(got[1], json!({ "done": "k1" }));
    assert_eq!(got[2], json!({ "ready": true }));

    // The start after that does not repeat it.
    let before = rig.received().len();
    let pid = rig.pid(2);
    rig.plugin.clear();
    wait_until("the listener to stop", || !rig::alive(pid));
    rig.load();
    rig.pid(3);
    let got = rig.wait_received(before + 2).split_off(before);
    assert!(got[0].get("blocks").is_some(), "{got:?}");
    assert_eq!(got[1], json!({ "ready": true }));
}

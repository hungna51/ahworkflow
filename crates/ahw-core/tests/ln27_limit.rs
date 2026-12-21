//! G7 L4, LN-27 to LN-29: `max_in_flight` of a source block (spec items 23, 24, 26, 47).

use ahw_core::engine::BlockState;
use serde_json::{Value, json};

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, listen_toml, scripted, wait_until};

/// A script that sends one `job` line per key at `n1`, each with `don`.
fn jobs(keys: &[&str], don: Value) -> Vec<Value> {
    let mut script = vec![json!({ "expect": "ready" })];
    for key in keys {
        let job = json!({ "block": "n1", "key": key, "outputs": { "don": don } });
        script.push(json!({ "send": { "job": job } }));
    }
    script
}

fn settle() {
    std::thread::sleep(std::time::Duration::from_millis(1000));
}

#[test]
fn ln_27_one_job_runs_and_the_rest_wait_in_order() {
    let keys = ["k1", "k2", "k3"];
    let rig = ListenRig::limited(
        &jobs(&keys, json!(1)),
        &["sleep", "1"],
        json!({ "max_in_flight": 1 }),
    );
    rig.host.start().unwrap();
    let mut most = 0;
    wait_until("the three jobs to finish", || {
        most = most.max(rig.at("x"));
        let done = |k: &&str| rig.job_of(k).is_some_and(|j| rig.done("x", &j));
        keys.iter().all(done)
    });
    assert_eq!(most, 1, "never two at once");
    let ran: Vec<(u64, u64)> = (keys.iter())
        .map(|k| rig.ran("x", &rig.job_of(k).unwrap()))
        .collect();
    assert!(
        ran[0].1 <= ran[1].0 && ran[1].1 <= ran[2].0,
        "in the order they came: {ran:?}"
    );
}

#[test]
fn ln_27_a_limit_that_is_not_a_number_from_1_counts_as_1() {
    for bad in [json!(0), json!(-1), json!("x")] {
        let config = json!({ "max_in_flight": bad });
        let rig = ListenRig::limited(&jobs(&["k1", "k2"], json!(1)), &["echo"], config);
        rig.host.pause("x").unwrap();
        rig.host.start().unwrap();
        rig.wait_count("ack", 2);
        wait_until("the first job to reach x", || rig.at("x") == 1);
        settle();
        assert_eq!(
            (rig.at("x"), rig.queued("n1")),
            (1, 1),
            "max_in_flight {bad}"
        );
    }
}

#[test]
fn ln_27_a_raised_limit_counts_from_the_next_job_without_a_restart() {
    let script = jobs(&["k1", "k2", "k3"], json!(1));
    let mut rig = ListenRig::limited(&script, &["echo"], json!({ "max_in_flight": 1 }));
    rig.host.pause("x").unwrap();
    rig.host.start().unwrap();
    rig.wait_count("ack", 3);
    wait_until("the first job to reach x", || rig.at("x") == 1);
    settle();
    assert_eq!(rig.at("x"), 1);

    rig.set_config("n1", json!({ "max_in_flight": 2 }));
    wait_until("the second job to reach x", || rig.at("x") == 2);
    settle();
    assert_eq!((rig.at("x"), rig.queued("n1")), (2, 1));
}

fn port(name: &str) -> Value {
    json!([{ "name": name, "type": "json" }])
}

/// `n1` (limit 1) feeding one block `next`, with two jobs sent.
fn feeding(next: Value, to: &str) -> ListenRig {
    let n1 = json!({ "id": "n1", "kind": "ln-nguon", "outputs": port("don"),
        "config": { "max_in_flight": 1 } });
    let wires = json!([{ "from": "n1.don", "to": to }]);
    let script = jobs(&["k1", "k2"], json!(1));
    let rig = ListenRig::wired(&listen_toml(&scripted()), &script, json!([n1, next]), wires);
    rig.host.start().unwrap();
    rig
}

#[test]
fn ln_28_a_job_waiting_for_approval_does_not_count() {
    let outs =
        json!([{ "name": "approved", "type": "json" }, { "name": "rejected", "type": "json" }]);
    let ap = json!({ "id": "ap", "kind": "approval", "inputs": port("in"), "outputs": outs });
    // The rig has no approval type: register it for this test.
    let rig = feeding_with_approval(ap);
    wait_until("both jobs to wait for approval", || {
        rig.host.pending().unwrap().len() == 2
    });
}

fn feeding_with_approval(ap: Value) -> ListenRig {
    let n1 = json!({ "id": "n1", "kind": "ln-nguon", "outputs": port("don"),
        "config": { "max_in_flight": 1 } });
    let wires = json!([{ "from": "n1.don", "to": "ap.in" }]);
    let script = jobs(&["k1", "k2"], json!(1));
    // Loaded without the approval block first: the rig's context learns the type below.
    let mut rig = ListenRig::wired(
        &listen_toml(&scripted()),
        &script,
        json!([n1.clone()]),
        json!([]),
    );
    rig.keep(ahw_core::registry::register_approval(&rig.ctx).unwrap());
    let flow = json!({ "schema_version": 1, "blocks": [n1, ap], "wires": wires });
    std::fs::write(rig.wf().join("workflow.json"), flow.to_string()).unwrap();
    rig.host.start().unwrap();
    rig
}

#[test]
fn ln_28_a_job_waiting_for_the_plugin_does_not_count() {
    let m = json!({ "id": "m", "kind": "ln-cho", "inputs": port("in"), "outputs": port("out") });
    let rig = feeding(m, "m.in");
    wait_until("both jobs to park", || {
        rig::files_in(&rig.wf().join("state/parked/m")) == 2
    });
}

#[test]
fn ln_28_a_job_held_at_a_block_paused_by_an_error_still_counts() {
    let x = json!({ "id": "x", "kind": "process", "inputs": port("don"), "outputs": port("don"),
        "config": { "command": [rig::TEST_PLUGIN, "exit", "1"] } });
    let rig = feeding(x, "x.don");
    wait_until("x to pause", || {
        matches!(rig.state("x"), BlockState::PausedError { .. })
    });
    rig.wait_count("ack", 2);
    settle();
    assert_eq!(
        (rig.at("x"), rig.queued("n1")),
        (1, 1),
        "the second job still waits"
    );
}

#[test]
fn ln_29_a_job_and_its_child_jobs_count_as_one() {
    let blocks = json!([
        { "id": "n1", "kind": "ln-nguon", "outputs": port("don"), "config": { "max_in_flight": 1 } },
        { "id": "s", "kind": "split", "inputs": port("in"), "outputs": port("item") },
        { "id": "y", "kind": "process", "config": { "command": [rig::TEST_PLUGIN, "echo"] },
          "inputs": port("in"), "outputs": port("in") },
    ]);
    let wires = json!([{ "from": "n1.don", "to": "s.in" }, { "from": "s.item", "to": "y.in" }]);
    let script = jobs(&["k1", "k2"], json!([1, 2, 3]));
    let rig = ListenRig::wired(&listen_toml(&scripted()), &script, blocks, wires);
    rig.host.pause("y").unwrap();
    rig.host.start().unwrap();
    rig.wait_count("ack", 2);
    wait_until("three child jobs at y", || rig.at("y") == 3);
    settle();
    assert_eq!(
        rig.jobs_at("s").len(),
        1,
        "the second job waits for all three children"
    );

    rig.host.resume("y").unwrap();
    wait_until("the second job to leave the source block", || {
        rig.jobs_at("s").len() == 2
    });
    let first = rig.job_of("k1").unwrap();
    let children = rig.jobs_at("y");
    let children: Vec<&String> = children.iter().filter(|j| j.starts_with(&first)).collect();
    assert!(
        children.iter().all(|j| rig.done("y", j)),
        "only after the three were done"
    );
}

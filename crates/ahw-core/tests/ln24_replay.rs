//! G7 L3, LN-24 and LN-25: parked jobs outlive the engine and the listener; `cancel` (spec items 19, 20, 43, 50).

use serde_json::{Value, json};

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

fn two_parked() -> (ListenRig, String, String) {
    let rig = ListenRig::through(&[], "ln-cho", json!({}));
    rig.host.start().unwrap();
    let (first, second) = (rig.park("mot"), rig.park("hai"));
    rig.wait_count("wait", 2);
    (rig, first, second)
}

/// What a newly started listener got up to `ready`: `blocks`, then one `wait` per job of
/// `jobs`, then `ready`.
fn replayed(rig: &ListenRig, from: usize, jobs: &[&str]) {
    let got = rig.wait_since(from, jobs.len() + 2);
    assert!(got[0].get("blocks").is_some(), "{got:?}");
    let keys: Vec<&str> = (got[1..=jobs.len()].iter())
        .map(|l| l["wait"]["key"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(keys, jobs, "{got:?}");
    assert_eq!(got[jobs.len() + 1], json!({ "ready": true }));
}

#[test]
fn ln_24_parked_jobs_stay_parked_over_a_restart_and_are_sent_again() {
    let (mut rig, first, second) = two_parked();
    let before = rig.received().len();
    rig.host.stop().unwrap();
    rig.host.start().unwrap();
    rig.pid(2);
    replayed(&rig, before, &[&first, &second]);
    assert!(rig.parked("m", &first) && rig.parked("m", &second));

    rig.relisten(&[ready(), resume(&first, json!({ "outputs": { "out": 1 } }))]);
    wait_until("y to finish the resumed job", || rig.done("y", &first));
    assert!(rig.parked("m", &second));
}

#[test]
fn ln_24_parked_jobs_outlive_the_plugin_being_switched_off() {
    let (mut rig, first, second) = two_parked();
    let pid = rig.pid(1);
    rig.plugin.clear();
    wait_until("the listener to stop", || !rig::alive(pid));
    rig.host.stop().unwrap();
    assert!(rig.parked("m", &first) && rig.parked("m", &second));

    let before = rig.received().len();
    rig.script(&[ready(), resume(&second, json!({ "outputs": { "out": 2 } }))]);
    rig.load();
    rig.host.start().unwrap();
    replayed(&rig, before, &[&first, &second]);
    wait_until("y to finish the resumed job", || rig.done("y", &second));
}

#[test]
fn ln_25_cancelling_a_parked_job_tells_the_listener() {
    let (rig, first, second) = two_parked();
    rig.host.cancel(&first).unwrap();
    rig.wait_count("cancel", 1);
    assert!(rig.received().contains(&json!({ "cancel": first })));
    assert!(!rig.parked("m", &first) && rig.parked("m", &second));
}

#[test]
fn ln_25_a_job_cancelled_while_the_listener_was_down_is_not_sent_again() {
    let (mut rig, first, second) = two_parked();
    let pid = rig.pid(1);
    rig.plugin.clear();
    wait_until("the listener to stop", || !rig::alive(pid));
    rig.host.cancel(&first).unwrap();

    let before = rig.received().len();
    rig.load();
    rig.pid(2);
    replayed(&rig, before, &[&second]);
    std::thread::sleep(std::time::Duration::from_millis(1000));
    assert_eq!(rig.count("cancel"), 0);
}

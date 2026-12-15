//! G7 L1, LN-07: stopping a listener leaves no process behind (spec items 8, N3).

use serde_json::json;
use std::time::{Duration, Instant};

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, alive, listen_toml, scripted, wait_until};

fn one() -> serde_json::Value {
    json!([{ "id": "n1", "kind": "ln-nguon" }])
}

#[test]
fn ln_07_stopping_the_engine_closes_stdin_and_the_listener_leaves() {
    let rig = ListenRig::new(&listen_toml(&scripted()), &[], one());
    rig.host.start().unwrap();
    let pid = rig.pid(1);
    rig.wait_received(2);
    let at = Instant::now();
    rig.host.stop().unwrap();
    assert!(!alive(pid));
    assert!(at.elapsed() < Duration::from_secs(3), "{:?}", at.elapsed());
}

#[test]
fn ln_07_a_listener_that_ignores_stdin_is_killed_within_seven_seconds() {
    let script = [json!({ "sleep_ms": 60_000 })];
    let rig = ListenRig::new(&listen_toml(&scripted()), &script, one());
    rig.host.start().unwrap();
    let pid = rig.pid(1);
    let at = Instant::now();
    rig.host.stop().unwrap();
    assert!(!alive(pid));
    assert!(at.elapsed() < Duration::from_secs(7), "{:?}", at.elapsed());
}

#[test]
fn ln_07_a_child_of_the_listener_goes_with_it() {
    let script = [json!({ "spawn_idle": true })];
    let rig = ListenRig::new(&listen_toml(&scripted()), &script, one());
    rig.host.start().unwrap();
    let pid = rig.pid(1);
    let file = rig.plugin_dir().join("child.pid");
    wait_until("the child to start", || file.exists());
    wait_until("the child's pid", || {
        !std::fs::read_to_string(&file).unwrap().is_empty()
    });
    let child: u64 = std::fs::read_to_string(&file).unwrap().parse().unwrap();
    assert!(alive(child));
    rig.host.stop().unwrap();
    wait_until("both processes to be gone", || !alive(pid) && !alive(child));
}

#[test]
fn ln_07_switching_the_plugin_off_stops_the_listener_but_not_the_engine() {
    let mut rig = ListenRig::new(&listen_toml(&scripted()), &[], one());
    rig.host.start().unwrap();
    let pid = rig.pid(1);
    rig.plugin.clear();
    wait_until("the listener to stop", || !alive(pid));
    assert_eq!(rig.host.status(), ahw_core::host::Status::Running);
}

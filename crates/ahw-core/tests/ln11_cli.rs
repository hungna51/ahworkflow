//! G7 L1, LN-11: `ahw run` starts the listener, `ahw step` does not (spec item 51).

use serde_json::json;
use std::process::{Command, Stdio};

#[path = "support/plugin_rig.rs"]
#[allow(dead_code)]
mod rig;
use rig::{ListenRig, alive, listen_toml, scripted, wait_until};

fn ahw(rig: &ListenRig, cmd: &str) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ahw"));
    c.arg(cmd)
        .arg(rig.wf())
        .env("AHW_DATA_DIR", rig.tmp.path())
        .env("AHW_SECRETS", "memory")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c
}

fn one() -> serde_json::Value {
    json!([{ "id": "n1", "kind": "ln-nguon" }])
}

#[test]
fn ln_11_ahw_run_starts_the_listener_and_sends_blocks() {
    // The rig only lays out the folders here; `ahw` is the engine.
    let rig = ListenRig::new(&listen_toml(&scripted()), &[], one());
    let mut run = ahw(&rig, "run").spawn().unwrap();
    let got = rig.wait_received(2);
    assert_eq!(got[0]["blocks"][0]["id"], "n1");
    assert_eq!(got[1], json!({ "ready": true }));
    let pid = rig.pid(1);
    run.kill().unwrap();
    run.wait().unwrap();
    wait_until("the listener to go with ahw", || !alive(pid));
}

#[test]
fn ln_11_ahw_step_starts_no_listener() {
    let rig = ListenRig::new(&listen_toml(&scripted()), &[], one());
    let status = ahw(&rig, "step").status().unwrap();
    assert!(status.success());
    assert!(rig.starts().is_empty());
}

#[test]
fn ln_19_ahw_trigger_at_a_source_block_is_refused() {
    let rig = ListenRig::new(&listen_toml(&scripted()), &[], one());
    let out = ahw(&rig, "trigger")
        .args(["n1", "--text", "x"])
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("module nguồn"), "{err}");
    assert!(rig.jobs_at("n1").is_empty(), "no job");
    let queued = std::fs::read_dir(rig.wf().join("state/queues/n1"));
    assert_eq!(queued.map_or(0, Iterator::count), 0);
}

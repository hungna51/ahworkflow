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

#[test]
fn ln_37_ahw_plugin_install_names_the_listen_command_as_kept_running() {
    let rig = ListenRig::new(&listen_toml(&scripted()), &[], one());
    // Installed from a copy: the rig's own plugin folder is already in the data folder.
    let src = rig.tmp.path().join("nguon").join("q");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::copy(
        rig.plugin_dir().join("plugin.toml"),
        src.join("plugin.toml"),
    )
    .unwrap();
    let toml = std::fs::read_to_string(src.join("plugin.toml")).unwrap();
    // Other kinds than plugin `p`, which holds these already.
    std::fs::write(src.join("plugin.toml"), toml.replace("\"ln-", "\"lq-")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .args(["plugin", "install"])
        .arg(&src)
        .env("AHW_DATA_DIR", rig.tmp.path())
        .env("AHW_SECRETS", "memory")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{text} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let listen = text
        .lines()
        .find(|l| l.starts_with("runs\tlisten"))
        .expect(&text);
    assert!(listen.contains("script.jsonl"), "{listen}");
    assert!(listen.contains("kept running while a workflow"), "{listen}");
    let block = text
        .lines()
        .find(|l| l.starts_with("runs\tblock"))
        .expect(&text);
    assert!(!block.contains("kept running"), "{block}");
}

#[test]
fn ln_39_ahw_status_lists_the_jobs_waiting_for_a_plugin() {
    let rig = ListenRig::through(&[], "ln-cho", json!({}));
    rig.host.start().unwrap();
    let job = rig.park("x");
    rig.host.stop().unwrap();
    let out = ahw(&rig, "status").stdout(Stdio::piped()).output().unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(
        text.trim(),
        format!("waiting\tm\t{job}\tm"),
        "block, job, reason"
    );
}

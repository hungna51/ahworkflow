//! Killing the host process leaves no tool behind (Windows Job Object).

#![cfg(windows)]

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::json;

const AHW: &str = env!("CARGO_BIN_EXE_ahw");
const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn alive(pid: u32) -> bool {
    let out = Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&pid.to_string())
}

fn find_child_pid(dir: &Path) -> Option<u32> {
    let ws = dir.join("workspaces");
    for block in fs::read_dir(ws).ok()?.flatten() {
        for job in fs::read_dir(block.path()).ok()?.flatten() {
            if let Ok(pid) = fs::read_to_string(job.path().join("child.pid")) {
                return pid.trim().parse().ok();
            }
        }
    }
    None
}

#[test]
fn w08_01_killing_the_host_ends_the_tool_and_its_helper() {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "src", "kind": "manual_input", "outputs": [{ "name": "text", "type": "json" }] },
        { "id": "t", "kind": "process", "config": { "command": [PLUGIN, "tree"] },
          "inputs": [{ "name": "in", "type": "json" }], "outputs": [{ "name": "out", "type": "json" }] }
    ], "wires": [{ "from": "src.text", "to": "t.in" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let dir = tmp.path().to_str().unwrap();
    let trig = Command::new(AHW)
        .args(["trigger", dir, "src", "--text", "x"])
        .output()
        .unwrap();
    assert!(trig.status.success());

    let mut host = Command::new(AHW)
        .args(["run", dir])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let end = Instant::now() + Duration::from_secs(30);
    let helper = loop {
        if let Some(pid) = find_child_pid(tmp.path()) {
            break pid;
        }
        assert!(Instant::now() < end, "the tool never started its helper");
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(alive(helper), "the helper runs before the kill");

    // Not a polite stop: the host gets no chance to clean up.
    host.kill().unwrap();
    host.wait().unwrap();
    let end = Instant::now() + Duration::from_secs(10);
    while alive(helper) {
        if Instant::now() > end {
            // Do not leave it running for the next test run.
            let _ = Command::new("taskkill")
                .args(["/F", "/PID", &helper.to_string()])
                .output();
            panic!("the helper outlived its killed host");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

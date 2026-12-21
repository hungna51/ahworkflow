//! KH-58 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B3; item 37): a workflow run by `ahw run`
//! goes on from the kept conversation and never pings.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::process::{Command, Stdio};

use ahw_core::ai::models::ModelKind;
use keep_rig::{Kr, wait_until};
use serde_json::json;

#[test]
fn kh58_ahw_run_does_not_ping() {
    let step = json!({ "text": "xong", "tokens_in": 2000, "tokens_out": 2, "cache_read": 1000 });
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [step] }),
        &[("ai1", json!({ "tools": null, "keepwarm": true }))],
    );
    let (j1, j2) = (kr.queue("D-1"), kr.queue("D-1"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .args(["run", kr.wf().to_str().unwrap()])
        .env("AHW_DATA_DIR", kr.data())
        .env("AHW_SECRETS", "memory")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let both = wait_until(30, || kr.done("ai1", &j1) && kr.done("ai1", &j2));
    std::thread::sleep(std::time::Duration::from_millis(1500));
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(both, "both jobs finished");
    let resumed = [&j1, &j2]
        .iter()
        .any(|j| kr.of_kind(j, "ai_keep")[0]["action"] == "resume");
    assert!(resumed, "the second job went on from the first");
    assert_eq!(
        kr.fake.requests().len(),
        2,
        "one call for each job, no ping"
    );
    assert!(
        !keep_rig::keep_dir(&kr, "ai1")
            .join("keepwarm.jsonl")
            .exists()
    );
}

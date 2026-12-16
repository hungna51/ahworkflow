//! KH-23, KH-24 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1; items 23, 55, K3): a process
//! killed at any moment leaves the kept conversation as it was before the turn or with the whole
//! turn; a job run again after its turn was saved does not save it twice.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::process::{Command, Stdio};
use std::time::Duration;

use ahw_core::ai::models::ModelKind;
use ahw_core::store::Queue;
use keep_rig::{Kr, texts};
use serde_json::json;

fn text(t: &str) -> serde_json::Value {
    json!({ "text": t, "tokens_in": 5, "tokens_out": 2 })
}

#[test]
fn kh23_a_killed_run_leaves_the_file_whole() {
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [{ "delay_ms": 300, "text": "xong", "tokens_in": 5, "tokens_out": 2 }] }),
        &[("ai1", json!({ "tools": null }))],
    );
    // A fixed seed: 20 moments between 100 ms and 1 s after the process starts.
    let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
    let mut previous = 0usize;
    let mut full_turns = 0;
    let mut pending: Option<String> = None;
    for round in 0..20 {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let wait = 100 + (seed >> 33) % 900;
        // One job at a time, so a run finishes at most one turn.
        if pending.as_ref().is_none_or(|j| kr.done("ai1", j)) {
            pending = Some(kr.queue("D-1"));
        }
        let mut child = Command::new(env!("CARGO_BIN_EXE_ahw"))
            .args(["run", kr.wf().to_str().unwrap()])
            .env("AHW_DATA_DIR", kr.data())
            .env("AHW_SECRETS", "memory")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(wait));
        child.kill().unwrap();
        child.wait().unwrap();

        let path = kr.conv_path("ai1", "D-1");
        if !path.exists() {
            assert_eq!(previous, 0, "round {round}: the file was there and is gone");
            continue;
        }
        let conv = kr
            .conv("ai1", "D-1")
            .unwrap_or_else(|| panic!("round {round}: not readable"));
        let turns = conv["turns"].as_array().unwrap().len();
        assert!(
            turns == previous || turns == previous + 2 || previous == 0 && turns == 2,
            "round {round}: {turns} messages after {previous}"
        );
        full_turns += usize::from(turns > previous);
        previous = turns;
    }
    assert!(
        full_turns > 0,
        "no run got far enough to save a turn: the seed tests nothing"
    );
}

#[test]
fn kh24_a_job_run_again_does_not_save_its_turn_twice() {
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [text("đáp1"), text("đáp2"), text("đáp3")] }),
        &[("ai1", json!({ "tools": null }))],
    );
    kr.go("D-1");
    let j2 = kr.go("D-1");
    assert_eq!(kr.conv("ai1", "D-1").unwrap()["last_job"], json!(j2));

    // The engine died after the save and before `done.json`: J2 is inflight, not done.
    let queue = Queue::open(&kr.wf(), "ai1").unwrap();
    queue.push(&j2, b"{}").unwrap();
    queue.take().unwrap();
    std::fs::remove_file(kr.wf().join("workspaces/ai1").join(&j2).join("done.json")).unwrap();
    kr.drain();

    let body = &kr.bodies()[2];
    let msgs = texts(body);
    assert_eq!(msgs.len(), 3, "turn 1 and the prompt of J2: {msgs:?}");
    assert_eq!(msgs[1].1, "đáp1");
    let conv = kr.conv("ai1", "D-1").unwrap();
    let turns = conv["turns"].as_array().unwrap();
    assert_eq!(turns.len(), 4);
    assert_eq!(turns[3]["text"], "đáp3");
    assert_eq!(turns[1]["text"], "đáp1");
}

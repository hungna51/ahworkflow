//! KH-64 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B3; N6, N9): pings, even failing ones, do
//! not change a job, and the marks of jobs waiting for a plugin are not touched.
//!
//! Not covered here: a job really waiting at `ahw-test-plugin wait75` and the `resume` line of
//! its plugin; the marker file stands for it, and `Keepwarm` has no code that reads `state/parked`.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;

use keep_rig::{Kr, j1_step, warm_rig};
use serde_json::json;

fn rig() -> Kr {
    let boom = json!({ "status": 500 });
    let other = json!({ "text": "d2", "tokens_in": 5, "tokens_out": 1 });
    warm_rig(
        vec![boom, other],
        json!({ "keepwarm_breakeven": false, "max_steps": 20 }),
    )
}

#[test]
fn kh64_a_failing_ping_does_not_touch_other_jobs() {
    let kr = rig();
    kr.go("D-1");
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 50, 0);
    assert_eq!(kr.pings("ai1")[0]["result"], "error");
    // A job of another key runs as it always did, and no block is paused by the ping.
    let j = kr.go("D-2");
    assert!(kr.done("ai1", &j));
    assert!(!kr.kinds(&j).contains(&"block_paused".to_owned()));
    assert_eq!(
        kr.engine.block_state("ai1").unwrap(),
        ahw_core::engine::BlockState::Running
    );
    let _ = j1_step();
}

#[test]
fn kh64_the_marks_of_parked_jobs_stay_byte_for_byte() {
    let kr = rig();
    kr.go("D-1");
    let mark = kr.wf().join("state/parked/ai1");
    fs::create_dir_all(&mark).unwrap();
    let path = mark.join("JOB1.json");
    fs::write(&path, r#"{"key":"k","reason":"wait","since_ms":1}"#).unwrap();
    let before = fs::read(&path).unwrap();
    let kw = kr.kw();
    for m in 0..10 {
        kr.tick(&kw, m * 10, 0);
    }
    assert_eq!(fs::read(&path).unwrap(), before);
}

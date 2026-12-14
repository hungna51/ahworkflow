//! G5d1 D2: the tools that steer a run (AS-08, AS-09).

use std::time::{Duration, Instant};

use ahw_core::assistant::{AssistantSettings, Level};
use ahw_core::host::Status;
use serde_json::{Value, json};

#[path = "support/tool_rig.rs"]
mod tool_rig;
use tool_rig::rig;

fn state(r: &tool_rig::ToolRig, block: &str) -> Value {
    let s = r
        .tools
        .call("get_status", &json!({"workflow": "wf"}))
        .unwrap();
    s["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == block)
        .unwrap()["state"]["state"]
        .clone()
}

#[test]
fn as08_pause_and_resume_change_the_right_block() {
    let r = rig();
    let a = |n: &str, b: &str| r.tools.call(n, &json!({"workflow": "wf", "block": b}));
    a("pause_block", "b").unwrap();
    assert_eq!(
        (state(&r, "a"), state(&r, "b")),
        (json!("running"), json!("paused_manual"))
    );
    a("resume_block", "b").unwrap();
    assert_eq!(state(&r, "b"), json!("running"));
    for tool in ["pause_block", "resume_block", "create_job"] {
        let err = a(tool, "zz").unwrap_err();
        assert!(err.contains("zz"), "{tool}: {err}");
    }
    assert!(
        r.tools
            .call("pause_block", &json!({"workflow": "nope", "block": "a"}))
            .unwrap_err()
            .contains("nope")
    );
}

#[test]
fn as08_run_and_step() {
    let r = rig();
    // step: one job at `a`, then it runs at the next step.
    r.tools
        .call(
            "create_job",
            &json!({"workflow": "wf", "block": "a", "text": "hi"}),
        )
        .unwrap();
    assert!(
        r.tools.call("step", &json!({"workflow": "wf"})).unwrap()["blocks_run"]
            .as_u64()
            .unwrap()
            >= 1
    );

    r.tools.call("run", &json!({"workflow": "wf"})).unwrap();
    let host = r.host.engine_of("wf");
    let until = Instant::now() + Duration::from_secs(5);
    while host.status() != Status::Running && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(host.status(), Status::Running);
    assert!(
        r.tools.call("step", &json!({"workflow": "wf"})).is_err(),
        "no step while running"
    );
    host.stop().unwrap();
}

#[test]
fn as09_create_job_is_direct_without_an_ai_block_and_asks_with_one() {
    let r = rig();
    let plain = json!({"workflow": "wf", "block": "a", "text": "x"});
    let smart = json!({"workflow": "smart", "block": "a", "text": "x"});
    assert_eq!(r.tools.level("create_job", &plain).unwrap(), Level::Direct);
    assert_eq!(r.tools.level("create_job", &smart).unwrap(), Level::Ask);
    assert_eq!(
        r.tools.call("create_job", &plain).unwrap()["jobs"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Not even a changed setting lowers it.
    let settings = AssistantSettings {
        levels: [("create_job".to_owned(), Level::Direct)].into(),
        ..Default::default()
    };
    settings.save(r.dir.path()).unwrap();
    assert_eq!(r.tools.level("create_job", &smart).unwrap(), Level::Ask);
}

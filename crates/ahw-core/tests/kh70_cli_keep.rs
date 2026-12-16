//! KH-70, KH-71, KH-72 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B4; items 10 to 14, 42, 55):
//! what of a conversation is kept for a `cli` model, and how its turns hold.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;

use ahw_core::ai::keep;
use ahw_core::ai::models::{ModelKind, Models};
use ahw_core::command::add_model;
use ahw_core::store::Queue;
use keep_rig::{HOUR, Kr, model_def, wait_until};
use serde_json::{Value, json};

fn rig(over: Value, window: u64) -> Kr {
    let mut cfg = json!({ "tools": ["read"], "keep_key": "D-1" });
    cfg.as_object_mut()
        .unwrap()
        .extend(over.as_object().unwrap().clone());
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [{ "text": "x" }] }),
        &[("ai1", cfg)],
    );
    kr.make_cli("session", true, window);
    kr
}

fn has_resume(kr: &Kr, n: usize) -> bool {
    kr.cli_args(n).contains(&"--resume".to_owned())
}

#[test]
fn kh70_only_the_sessions_are_kept_and_the_rest_follows_the_same_rules() {
    let long = format!("LOI-NHAC-KH70 {}", "x".repeat(5000));
    let kr = rig(json!({ "prompt": long }), 100);
    kr.go("một");
    let j2 = kr.go("hai");
    assert_eq!(kr.cli_calls().len(), 2, "no call to summarise");
    assert_eq!(kr.of_kind(&j2, "ai_call").len(), 1);
    let file = fs::read_to_string(kr.conv_path("ai1", "D-1")).unwrap();
    assert!(!file.contains("LOI-NHAC-KH70"));

    // Deleting forgets the session; the CLI's own store stays.
    assert!(keep::delete(&kr.wf(), "ai1", "D-1", keep_rig::T0).unwrap());
    assert!(kr.cli_dir().join("sessions/s-1").is_dir());
}

#[test]
fn kh70_time_model_and_tools_end_the_going_on() {
    let kr = rig(json!({}), 100_000);
    kr.go("một");
    kr.clock.set(keep_rig::T0 + 8 * HOUR + 1);
    let j2 = kr.go("hai");
    assert_eq!(kr.keep_event(&j2), ("fresh".into(), "expired".into()));
    assert!(!has_resume(&kr, 1));

    let mut kr = rig(json!({}), 100_000);
    let mut m2 = model_def(ModelKind::OpenAi, &kr.fake.url, 100_000);
    m2.id = "m2".into();
    m2.kind = ModelKind::Cli;
    m2.endpoint = Models::open(kr.data().join("models.json")).list().unwrap()[0]
        .endpoint
        .clone();
    add_model(&Models::open(kr.data().join("models.json")), m2).unwrap();
    kr.go("một");
    kr.set_config("ai1", &json!({ "model": "m2" }));
    let j2 = kr.go("hai");
    assert_eq!(kr.keep_event(&j2), ("fresh".into(), "model_changed".into()));

    let mut kr = rig(json!({}), 100_000);
    kr.go("một");
    kr.set_config("ai1", &json!({ "tools": ["read", "write"] }));
    let j2 = kr.go("hai");
    assert_eq!(kr.keep_event(&j2), ("fresh".into(), "tools_changed".into()));
}

#[test]
fn kh71_a_failed_turn_leaves_the_list_and_a_rerun_does_not_add_twice() {
    let kr = rig(json!({}), 100_000);
    kr.cli_replies(&[json!({}), json!({ "fail": true })]);
    kr.go("một");
    kr.try_go("hai");
    let sessions = |kr: &Kr| {
        kr.conv("ai1", "D-1").unwrap()["sessions"]
            .as_array()
            .unwrap()
            .len()
    };
    assert_eq!(sessions(&kr), 1, "the failed turn is not kept");
    kr.retry("ai1");
    assert!(
        kr.cli_args(2).windows(2).any(|w| w == ["--resume", "s-1"]),
        "{:?}",
        kr.cli_args(2)
    );
    assert_eq!(sessions(&kr), 2);

    // The engine died after saving J2 and before `done.json`: J2 runs again from J1's session.
    let kr = rig(json!({}), 100_000);
    kr.go("một");
    let j2 = kr.go("hai");
    let queue = Queue::open(&kr.wf(), "ai1").unwrap();
    queue.push(&j2, b"{}").unwrap();
    queue.take().unwrap();
    fs::remove_file(kr.wf().join("workspaces/ai1").join(&j2).join("done.json")).unwrap();
    kr.drain();
    let calls = kr.cli_calls();
    assert!(
        calls[2]["args"].to_string().contains("s-1"),
        "{:?}",
        calls[2]["args"]
    );
    let conv = kr.conv("ai1", "D-1").unwrap();
    let mine = conv["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["job"] == json!(j2));
    assert_eq!(mine.count(), 1);
}

#[test]
fn kh72_two_jobs_of_a_key_never_run_the_cli_together() {
    let kr = rig(json!({ "concurrency": 2 }), 100_000);
    kr.cli_replies(&[json!({ "delay_ms": 1000 }), json!({ "delay_ms": 1000 })]);
    let (a, b) = (kr.queue("một"), kr.queue("hai"));
    let running = kr.run_bg();
    assert!(wait_until(30, || kr.done("ai1", &a) && kr.done("ai1", &b)));
    running.stop();
    let calls = kr.cli_calls();
    assert_eq!(calls.len(), 2);
    let end = |c: &Value| c["end_ms"].as_u64().unwrap();
    let start = |c: &Value| c["start_ms"].as_u64().unwrap();
    assert!(end(&calls[0]) <= start(&calls[1]), "{calls:?}");
    assert!(
        calls[1]["resume"].is_string(),
        "the later job goes on in the session of the first"
    );
}

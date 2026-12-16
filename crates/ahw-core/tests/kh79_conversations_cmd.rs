//! KH-79, KH-80, KH-82 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B5; items 46, 48, K19): to see
//! and delete the kept conversations through the common layer and through `ahw`.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::process::Command;
use std::time::{Duration, Instant};

use ahw_core::ai::models::ModelKind;
use ahw_core::command::{delete_conversation, list_conversations};
use keep_rig::{HOUR, Kr, T0, j1_step, read_step, warm_rig};
use serde_json::json;

fn warm_two() -> Kr {
    let steps = vec![j1_step(), read_step()];
    let kr = warm_rig(steps, json!({ "keepwarm_breakeven": false }));
    kr.go("D-1");
    kr.go("D-2");
    kr
}

#[test]
fn kh79_the_list_says_what_the_panel_shows() {
    let kr = warm_two();
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    kr.tick(&kw, 50, 0);
    let all = list_conversations(&kr.wf(), T0 + 50 * keep_rig::MIN);
    assert_eq!(all.len(), 2);
    let one = all.iter().find(|i| i.key == "D-1").unwrap();
    assert_eq!((one.module.as_str(), one.turns, one.warm), ("ai1", 1, true));
    assert_eq!(one.left_ms, 8 * HOUR - 50 * keep_rig::MIN);
    assert_eq!(one.pings, 1);
    assert!((one.spent_usd - 0.03).abs() < 1e-9);
}

#[test]
fn kh79_a_key_or_all_can_be_deleted_and_the_warm_keeping_stops() {
    let kr = warm_two();
    let kw = kr.kw();
    kr.tick(&kw, 0, 0);
    assert_eq!(
        delete_conversation(&kr.wf(), "ai1", Some("D-1"), T0).unwrap(),
        1
    );
    assert!(!kr.conv_path("ai1", "D-1").exists() && kr.conv_path("ai1", "D-2").is_file());
    assert_eq!(delete_conversation(&kr.wf(), "ai1", None, T0).unwrap(), 1);
    assert!(list_conversations(&kr.wf(), T0).is_empty());
    let stops: Vec<_> = kr
        .events_of("ai1")
        .into_iter()
        .filter(|(e, _)| e == "stop")
        .collect();
    assert_eq!(stops.len(), 2);
    assert!(stops.iter().all(|(_, r)| r == "deleted"));
}

#[test]
fn kh80_ahw_conversations_lists_and_deletes() {
    let kr = warm_two();
    let ahw = |args: &[&str]| {
        let wf = kr.wf();
        Command::new(env!("CARGO_BIN_EXE_ahw"))
            .arg("conversations")
            .arg(&wf)
            .args(args)
            .output()
            .unwrap()
    };
    let out = ahw(&["list"]);
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success());
    assert_eq!(text.lines().count(), 2, "{text}");
    assert!(
        text.lines()
            .all(|l| l.contains("ai1") && l.contains("1 lượt")),
        "{text}"
    );

    let out = ahw(&["delete", "ai1", "D-1"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("đã xóa 1 hội thoại"));
    assert!(!kr.conv_path("ai1", "D-1").exists());

    let out = ahw(&["delete", "ai1", "D-1"]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("không có hội thoại"));

    assert!(ahw(&["delete", "ai1", "--all"]).status.success());
    assert!(list_conversations(&kr.wf(), T0).is_empty());
}

#[test]
fn kh82_deleting_while_a_job_runs_keeps_what_it_loaded_and_its_own_turn() {
    let slow = json!({ "delay_ms": 2000, "text": "hai", "tokens_in": 5, "tokens_out": 1 });
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [{ "text": "một", "tokens_in": 5, "tokens_out": 1 }, slow] }),
        &[("ai1", json!({ "tools": null }))],
    );
    kr.go("D-1");
    std::thread::scope(|s| {
        let job = s.spawn(|| kr.go("D-1"));
        let until = Instant::now() + Duration::from_secs(5);
        while kr.fake.requests().len() < 2 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(ahw_core::ai::keep::delete(&kr.wf(), "ai1", "D-1", T0).unwrap());
        job.join().unwrap();
    });
    let conv = kr.conv("ai1", "D-1").expect("the turn of J2 was saved");
    assert_eq!(
        conv["turns"].as_array().unwrap().len(),
        4,
        "J1's turn and J2's"
    );
}

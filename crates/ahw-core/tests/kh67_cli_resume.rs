//! KH-67, KH-69 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B4; items 40, 41): a `cli` model
//! goes on in the session of the turn before, and starts a new one when it cannot.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use ahw_core::ai::models::ModelKind;
use keep_rig::Kr;
use serde_json::json;

fn rig(mode: &str, resume: bool) -> Kr {
    let kr = Kr::new(
        ModelKind::OpenAi,
        json!({ "steps": [{ "text": "x" }] }),
        &[(
            "ai1",
            json!({ "tools": null, "skills": ["s1"], "keep_key": "D-1" }),
        )],
    );
    kr.skill("s1", "kỹ năng một");
    kr.make_cli(mode, resume, 100_000);
    kr
}

#[test]
fn kh67_the_next_turn_goes_on_in_the_session_of_the_last() {
    let kr = rig("session", true);
    let j1 = kr.go("một");
    let conv = kr.conv("ai1", "D-1").unwrap();
    assert_eq!(conv["sessions"].as_array().unwrap().len(), 1);
    assert_eq!(conv["sessions"][0]["job"], json!(j1));
    assert_eq!(conv["sessions"][0]["session"], "s-1");
    assert!(
        !conv.to_string().contains("hỏi"),
        "no word of the prompt is kept"
    );
    assert!(
        kr.cli_calls()[0]["stdin"]
            .as_str()
            .unwrap()
            .contains("kỹ năng một")
    );

    let j2 = kr.go("hai");
    let args = kr.cli_args(1);
    assert!(
        args.windows(3)
            .any(|w| w == ["--resume", "s-1", "--fork-session"]),
        "{args:?}"
    );
    assert_eq!(
        kr.cli_calls()[1]["stdin"],
        "hỏi: hai",
        "only the new prompt"
    );
    let sessions: Vec<_> = kr.conv("ai1", "D-1").unwrap()["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["job"].clone(), s["session"].clone()))
        .collect();
    assert_eq!(
        sessions,
        [(json!(j1), json!("s-1")), (json!(j2), json!("s-2"))]
    );
    assert_eq!(kr.keep_event(&j2), ("resume".into(), String::new()));
}

#[test]
fn kh69_when_it_cannot_go_on_it_starts_a_session_and_the_job_does_not_fail() {
    let kr = rig("no-session", true);
    kr.go("một");
    let j2 = kr.go("hai");
    assert!(kr.done("ai1", &j2));
    assert!(!kr.cli_args(1).contains(&"--resume".to_owned()));
    assert_eq!(kr.keep_event(&j2), ("fresh".into(), "no_session".into()));

    let kr = rig("session", false);
    kr.go("một");
    let j2 = kr.go("hai");
    assert!(!kr.cli_args(1).contains(&"--resume".to_owned()));
    assert_eq!(kr.keep_event(&j2), ("fresh".into(), "no_resume".into()));

    let kr = rig("session-gone", true);
    kr.go("một");
    let j2 = kr.go("hai");
    assert!(kr.done("ai1", &j2));
    let calls = kr.cli_calls();
    assert_eq!(
        calls.len(),
        3,
        "the run with --resume failed, then one without"
    );
    assert!(calls[1]["resume"].is_string() && calls[2]["resume"].is_null());
    assert_eq!(
        kr.keep_event(&j2),
        ("fresh".into(), "session_missing".into())
    );
}

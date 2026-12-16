//! KH-16, KH-17, KH-18 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1; items 15 to 17): an old
//! conversation that is too long, or too big on disk, is summarised before it is used or saved.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;

use ahw_core::ai::keep_compact::SUMMARY_PROMPT;
use ahw_core::ai::models::ModelKind;
use keep_rig::{Kr, texts};
use serde_json::{Value, json};

fn text(t: &str) -> Value {
    json!({ "text": t, "tokens_in": 5, "tokens_out": 2 })
}

/// Three old turns of about 400, 400 and 76 estimated tokens (a token is 4 characters) in
/// place of what J1 saved; the window of the model is 1000 tokens.
fn old_turns() -> Vec<Value> {
    let long = |c: &str, n: usize| c.repeat(n);
    let big_turn = |n: u32| {
        vec![
            json!({ "role": "user", "text": format!("u{n} {}", long("a", 397)) }),
            json!({ "role": "assistant", "text": long("b", 1200), "tool_calls": [] }),
        ]
    };
    let mut turns = big_turn(1);
    turns.extend(big_turn(2));
    turns.extend([
        json!({ "role": "user", "text": "u3" }),
        json!({ "role": "assistant", "text": "", "tool_calls": [
            { "id": "t3", "name": "read", "input": { "x": 1 } }] }),
        json!({ "role": "tool", "id": "t3", "content": long("c", 200) }),
        json!({ "role": "assistant", "text": long("d", 100), "tool_calls": [] }),
    ]);
    turns
}

/// A rig whose J1 is done, with its saved turns replaced by `old_turns`.
fn rig(steps: Vec<Value>) -> Kr {
    let kr = Kr::with(
        ModelKind::OpenAi,
        json!({ "steps": steps }),
        &[("ai1", json!({ "tools": null }))],
        1000,
    );
    kr.go("D-1");
    let mut conv = kr.conv("ai1", "D-1").unwrap();
    conv["turns"] = Value::Array(old_turns());
    fs::write(kr.conv_path("ai1", "D-1"), conv.to_string()).unwrap();
    kr
}

fn tool_pairs_are_whole(body: &Value) {
    let msgs = body["messages"].as_array().unwrap();
    for (i, m) in msgs.iter().enumerate() {
        for call in m["tool_calls"].as_array().into_iter().flatten() {
            assert_eq!(msgs[i + 1]["role"], "tool", "{msgs:?}");
            assert_eq!(msgs[i + 1]["tool_call_id"], call["id"]);
        }
    }
}

#[test]
fn kh16_a_long_conversation_is_summarised_and_the_last_turn_stays() {
    let kr = rig(vec![text("xong"), text("Bản tóm tắt."), text("xong2")]);
    let j2 = kr.go("D-1");
    let bodies = kr.bodies();
    assert_eq!(bodies.len(), 3);

    let ask = &bodies[1];
    assert_eq!(ask["messages"][0]["content"], SUMMARY_PROMPT);
    assert!(!SUMMARY_PROMPT.to_lowercase().contains("trợ lý"));

    let msgs = texts(&bodies[2]);
    assert!(msgs[0].1.contains("Bản tóm tắt."), "{msgs:?}");
    let expect: Vec<_> = texts(&json!({ "messages": old_turns_as_openai() }));
    assert_eq!(
        &msgs[1..msgs.len() - 1],
        &expect[..],
        "the last turn as it was"
    );
    assert_eq!(
        msgs.last().unwrap(),
        &("user".to_owned(), "hỏi: D-1".to_owned())
    );
    tool_pairs_are_whole(&bodies[2]);

    assert_eq!(
        kr.of_kind(&j2, "ai_call").len(),
        2,
        "the summary is a call too"
    );
    assert_eq!(kr.keep_event(&j2).0, "resume");
}

/// The messages of the last turn of `old_turns` the way the `openai` kind sends them.
fn old_turns_as_openai() -> Value {
    json!([
        { "role": "user", "content": "u3" },
        { "role": "assistant", "content": "", "tool_calls": [] },
        { "role": "tool", "tool_call_id": "t3", "content": "c".repeat(200) },
        { "role": "assistant", "content": "d".repeat(100) }
    ])
}

#[test]
fn kh17_a_summary_that_fails_or_stays_too_long_starts_fresh() {
    let too_long = "y".repeat(4000);
    for summary in [json!({ "status": 500 }), text(&too_long)] {
        let kr = rig(vec![text("xong"), summary, text("xong2")]);
        let j2 = kr.go("D-1");
        assert_eq!(kr.keep_event(&j2), ("fresh".into(), "too_long".into()));
        let main = &kr.bodies()[2];
        assert_eq!(texts(main).len(), 1, "only the prompt of J2");
        assert!(kr.done("ai1", &j2));
    }
}

#[test]
fn kh17_a_turn_over_95_percent_of_the_window_fails_as_before() {
    let tool = json!({ "tool": { "name": "read", "input": { "x": 1 } },
                       "tokens_in": 980, "tokens_out": 2 });
    let kr = Kr::with(
        ModelKind::OpenAi,
        json!({ "steps": [tool, text("xong")] }),
        &[("ai1", json!({}))],
        1000,
    );
    let job = kr.try_go("D-1");
    let paused = kr.of_kind(&job, "block_paused");
    assert!(
        paused[0]["error"].as_str().unwrap().contains("vượt cửa sổ"),
        "{paused:?}"
    );
}

/// Two turns each with a 6 MB tool result.
fn big_tool() -> Value {
    json!({ "tool": { "name": "big", "input": { "bytes": 6_000_000 } },
            "tokens_in": 5, "tokens_out": 2 })
}

fn rig_big(steps: Vec<Value>) -> Kr {
    // A window far larger than the file, so only the size on disk makes it long.
    Kr::with(
        ModelKind::OpenAi,
        json!({ "steps": steps }),
        &[("ai1", json!({ "tools": ["big"] }))],
        100_000_000,
    )
}

#[test]
fn kh18_a_conversation_over_10_mb_is_summarised_before_it_is_saved() {
    let kr = rig_big(vec![
        big_tool(),
        text("xong"),
        big_tool(),
        text("xong2"),
        text("tóm tắt"),
    ]);
    kr.go("D-1");
    let size = fs::metadata(kr.conv_path("ai1", "D-1")).unwrap().len();
    assert!((5_900_000..7_000_000).contains(&size), "{size}");
    let j2 = kr.go("D-1");
    assert_eq!(kr.fake.requests().len(), 5, "the last call is the summary");
    let size = fs::metadata(kr.conv_path("ai1", "D-1")).unwrap().len();
    assert!(size <= 10 * 1024 * 1024, "{size}");
    assert_eq!(kr.conv("ai1", "D-1").unwrap()["last_job"], json!(j2));
}

#[test]
fn kh18_when_the_summary_fails_the_file_goes_and_the_job_still_finishes() {
    let steps = vec![
        big_tool(),
        text("xong"),
        big_tool(),
        text("xong2"),
        json!({ "status": 500 }),
    ];
    let kr = rig_big(steps);
    kr.go("D-1");
    let j2 = kr.go("D-1");
    assert!(kr.done("ai1", &j2));
    assert!(!kr.conv_path("ai1", "D-1").exists());
    let reasons: Vec<_> = kr
        .of_kind(&j2, "ai_keep")
        .iter()
        .map(|e| e["reason"].clone())
        .collect();
    assert!(reasons.contains(&json!("too_big")), "{reasons:?}");
}

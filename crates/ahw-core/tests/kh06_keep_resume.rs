//! KH-06 to KH-09 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1): a turn is saved whole, the
//! next job of the same key goes on from it, and a job with no conversation starts fresh.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use ahw_core::ai::models::ModelKind;
use keep_rig::{Kr, texts};
use serde_json::{Value, json};

const KINDS: [ModelKind; 2] = [ModelKind::Anthropic, ModelKind::OpenAi];

/// The first job asks for `read` with 10 KB of padding, then answers; later calls answer.
fn script() -> Value {
    json!({ "steps": [
        { "tool": { "name": "read", "input": { "pad": "x".repeat(10_000) } },
          "tokens_in": 10, "tokens_out": 2 },
        { "text": "xong", "tokens_in": 20, "tokens_out": 3 }
    ] })
}

fn rig(kind: ModelKind) -> Kr {
    Kr::new(kind, script(), &[("ai1", json!({}))])
}

#[test]
fn kh06_a_whole_turn_is_saved() {
    for kind in KINDS {
        let kr = rig(kind);
        let j1 = kr.go("D-1");
        let conv = kr.conv("ai1", "D-1").expect("a conversation file");
        let turns = conv["turns"].as_array().unwrap();
        assert_eq!(turns.len(), 4, "{conv}");
        assert_eq!(turns[0]["role"], "user");
        assert_eq!(turns[0]["text"], "hỏi: D-1");
        assert_eq!(turns[1]["role"], "assistant");
        assert_eq!(turns[1]["tool_calls"][0]["name"], "read");
        assert_eq!(turns[2]["role"], "tool");
        // The whole result, not the 4 KB the `ai_tool_result` event keeps.
        let content = turns[2]["content"].as_str().unwrap();
        assert!(content.len() >= 10_000, "{}", content.len());
        assert_eq!(turns[3]["role"], "assistant");
        assert_eq!(turns[3]["text"], "xong");
        assert_eq!(conv["last_job"], json!(j1));
        assert_eq!(conv["model"], "m1");
        assert_eq!(conv["keep_hours"], 8);
        let shown = kr.of_kind(&j1, "ai_tool_result")[0]["summary"].clone();
        assert!(shown.as_str().unwrap().len() < 5_000);
    }
}

#[test]
fn kh07_the_next_job_goes_on_from_the_saved_turns() {
    for kind in KINDS {
        let kr = rig(kind);
        let j1 = kr.go("D-1");
        let first_run = kr.bodies();
        let j2 = kr.go("D-1");
        assert_ne!(j1, j2);
        let j3 = kr.go("D-1");
        let all = kr.bodies();

        let j1_turn: Vec<_> = texts(&first_run[1]);
        let mut expect = j1_turn.clone();
        expect.push(("assistant".into(), "xong".into()));
        expect.push(("user".into(), "hỏi: D-1".into()));
        assert_eq!(texts(&all[2]), expect, "{kind:?}");

        let mut expect3 = expect.clone();
        expect3.push(("assistant".into(), "xong".into()));
        expect3.push(("user".into(), "hỏi: D-1".into()));
        assert_eq!(texts(&all[3]), expect3, "{kind:?}");

        let e2 = &kr.of_kind(&j2, "ai_keep")[0];
        assert_eq!(e2["action"], "resume");
        assert_eq!(e2["key"], "D-1");
        assert_eq!(e2["turns"], 1);
        assert_eq!(kr.of_kind(&j3, "ai_keep")[0]["turns"], 2);
    }
}

#[test]
fn kh08_with_no_conversation_the_job_starts_as_before() {
    let kept = rig(ModelKind::OpenAi);
    let plain = Kr::new(
        ModelKind::OpenAi,
        script(),
        &[("ai1", json!({ "keep": null, "keep_key": null }))],
    );
    let job = kept.go("D-1");
    plain.go("D-1");
    assert_eq!(kept.bodies()[0], plain.bodies()[0]);
    assert_eq!(kept.keep_event(&job), ("fresh".into(), "none".into()));
}

#[test]
fn kh09_skills_and_tools_come_from_the_current_config() {
    let mut kr = Kr::new(
        ModelKind::OpenAi,
        script(),
        &[("ai1", json!({ "skills": ["s1"] }))],
    );
    kr.skill("s1", "kỹ năng cũ");
    kr.go("D-1");
    assert_eq!(kr.bodies()[0]["messages"][0]["content"], "kỹ năng cũ");

    kr.skill("s1", "kỹ năng mới");
    // The same set of tools, said twice: not a change (item 13).
    kr.set_config("ai1", &json!({ "tools": ["read", "read"] }));
    let j2 = kr.go("D-1");
    assert_eq!(kr.keep_event(&j2).0, "resume");
    let body = &kr.bodies()[2];
    assert_eq!(body["messages"][0]["content"], "kỹ năng mới");
    assert_eq!(body["tools"].as_array().unwrap().len(), 2);
    assert_eq!(texts(body)[1].1, "hỏi: D-1", "the old turns are there");
}

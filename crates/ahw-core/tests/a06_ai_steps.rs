//! A-06 (docs/specs/G4-phong-ai-model/tests.md): a model that always asks for a tool stops at
//! `max_steps` with "quá số bước" and goes through the G1 retry (`retry` more attempts, each
//! from the first message); `max_steps` too small for the work is an error, enough is done.

#[path = "support/ai_rig.rs"]
mod ai_rig;
#[path = "support/fake_model.rs"]
mod fake_model;

use ahw_core::events::EventKind;
use ai_rig::{model, rig};
use fake_model::FakeModel;
use serde_json::json;

fn ask(tokens_in: u64) -> serde_json::Value {
    json!({ "tool": { "name": "peek", "input": { "q": 1 } }, "tokens_in": tokens_in, "tokens_out": 1 })
}

#[test]
fn a06_01_a_model_that_never_stops_asking_ends_at_max_steps_and_retries_from_the_start() {
    let fake = FakeModel::from_value(json!({ "steps": [ask(10)] }));
    let r = rig(
        model(&format!("{}/v1", fake.url), 100_000),
        json!({ "tools": ["peek"], "max_steps": 3, "retry": 1 }),
    );
    let job = r.start();

    let err = r.engine.step().unwrap_err().to_string();
    assert!(err.contains("quá số bước"), "{err}");
    // One attempt and one retry, each of `max_steps` calls.
    assert_eq!(fake.requests().len(), 6);
    // Every attempt asked for its tools; the last answer of an attempt is not run.
    let tool_calls = r
        .kinds(&job)
        .iter()
        .filter(|k| *k == "ai_tool_call")
        .count();
    assert_eq!(tool_calls, 4);
    assert!(r.kinds(&job).contains(&"block_paused".to_owned()));
    // Each attempt starts again from the first message.
    for req in fake.requests().chunks(3) {
        assert_eq!(req[0].body["messages"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn a06_02_max_steps_smaller_than_the_steps_needed_is_an_error_enough_is_done() {
    let script =
        json!({ "steps": [ask(10), { "text": "xong", "tokens_in": 20, "tokens_out": 2 }] });

    let fake = FakeModel::from_value(script.clone());
    let r = rig(
        model(&format!("{}/v1", fake.url), 100_000),
        json!({ "tools": ["peek"], "max_steps": 1 }),
    );
    r.start();
    let err = r.engine.step().unwrap_err().to_string();
    assert!(err.contains("quá số bước"), "{err}");

    let fake = FakeModel::from_value(script);
    let r = rig(
        model(&format!("{}/v1", fake.url), 100_000),
        json!({ "tools": ["peek"], "max_steps": 2 }),
    );
    let job = r.start();
    r.engine.step().unwrap();
    assert_eq!(r.out(&job), json!("xong"));
    let events = r.events(&job);
    let kinds = r.kinds(&job);
    let from = kinds.iter().rposition(|k| k == "started").unwrap();
    assert_eq!(
        kinds[from..],
        [
            "started",
            "ai_call",
            "ai_tool_call",
            "ai_tool_result",
            "ai_call",
            "ai_final",
            "finished"
        ]
    );
    let calls: Vec<_> = events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::AiCall {
                tokens_in,
                tokens_out,
                price_in,
                price_out,
                ..
            } => Some((*tokens_in, *tokens_out, *price_in, *price_out)),
            _ => None,
        })
        .collect();
    // Tokens come from the script; the unit prices of the model are in the event.
    assert_eq!(calls, [(10, 1, 2.0, 8.0), (20, 2, 2.0, 8.0)]);
    assert!(
        events
            .iter()
            .any(|e| e.kind == EventKind::AiFinal { steps: 2 })
    );
}

#[test]
fn a06_03_the_request_has_the_skills_as_system_and_the_input_in_the_prompt() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "text": "ok" }] }));
    let r = rig(
        model(&format!("{}/v1", fake.url), 100_000),
        json!({ "skills": ["s1", "s2"] }),
    );
    r.skill("s1", "---\nname: s1\n---\nmột");
    r.skill("s2", "hai");
    r.start();
    r.engine.step().unwrap();

    let body = &fake.requests()[0].body;
    assert_eq!(
        body["messages"],
        json!([
            { "role": "system", "content": "một\n\nhai" },
            { "role": "user", "content": "hỏi: x" }
        ])
    );
}

#[test]
fn a06_04_an_unknown_skill_or_tool_is_a_block_error_before_any_call() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "text": "ok" }] }));
    let r = rig(
        model(&format!("{}/v1", fake.url), 100_000),
        json!({ "skills": ["../x"] }),
    );
    r.start();
    let err = r.engine.step().unwrap_err().to_string();
    assert!(err.contains("skill `../x`"), "{err}");

    let r = rig(
        model(&format!("{}/v1", fake.url), 100_000),
        json!({ "tools": ["nope"] }),
    );
    r.start();
    let err = r.engine.step().unwrap_err().to_string();
    assert!(err.contains("công cụ `nope`"), "{err}");
    assert!(fake.requests().is_empty());
}

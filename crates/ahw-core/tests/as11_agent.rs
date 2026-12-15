//! G5d1 D3: the agent loop (AS-11 to AS-14).

use std::sync::atomic::AtomicBool;

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::agent::AgentError;
use ahw_core::assistant::session::SessionEvent as E;
use serde_json::json;

#[path = "support/agent_rig.rs"]
mod agent_rig;
#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/tool_rig.rs"]
mod tool_rig;
use agent_rig::{bodies, chat};
use fake_model::FakeModel;
use tool_rig::rig;

static NO: AtomicBool = AtomicBool::new(false);

fn pause_b() -> serde_json::Value {
    json!({"tool": {"name": "pause_block", "input": {"workflow": "wf", "block": "b"}}, "tokens_in": 100, "tokens_out": 10})
}

#[test]
fn as11_a_plain_answer_logs_user_and_assistant_with_cost() {
    let r = rig();
    let fake = FakeModel::from_value(
        json!({"steps": [{"text": "chào", "tokens_in": 1000, "tokens_out": 500}]}),
    );
    let c = chat(&r, &fake, 100_000, AssistantSettings::default());
    let out = c.agent.run_turn("xin chào", None, &NO).unwrap();
    assert_eq!((out.text.as_str(), out.steps), ("chào", 1));
    assert_eq!(c.kinds(), ["user", "assistant"]);
    let E::Assistant {
        text,
        tokens_in,
        tokens_out,
        cost,
    } = &c.events()[1]
    else {
        panic!()
    };
    assert_eq!(
        (text.as_str(), *tokens_in, *tokens_out),
        ("chào", 1000, 500)
    );
    assert!((cost - 0.006).abs() < 1e-9, "{cost}");
    assert_eq!(fake.requests().len(), 1);
}

#[test]
fn as12_a_tool_call_runs_and_its_result_goes_back_to_the_model() {
    let r = rig();
    let fake = FakeModel::from_value(
        json!({"steps": [pause_b(), {"text": "xong", "tokens_in": 120, "tokens_out": 5}]}),
    );
    let c = chat(&r, &fake, 100_000, AssistantSettings::default());
    c.agent.run_turn("tạm dừng khối b", None, &NO).unwrap();
    assert_eq!(c.kinds(), ["user", "tool_call", "tool_result", "assistant"]);
    let status = r
        .tools
        .call("get_status", &json!({"workflow": "wf"}))
        .unwrap();
    assert_eq!(status["blocks"][1]["state"]["state"], "paused_manual");
    let second = &bodies(&fake)[1];
    assert!(
        second.contains("tool_call_id") && second.contains("paused"),
        "{second}"
    );
    // The cost of the tool-calling call is in the turn's total.
    let E::Assistant {
        cost, tokens_out, ..
    } = &c.events()[3]
    else {
        panic!()
    };
    assert_eq!(*tokens_out, 15);
    assert!((cost - (100.0 * 2.0 + 10.0 * 8.0 + 120.0 * 2.0 + 5.0 * 8.0) / 1e6).abs() < 1e-9);
}

#[test]
fn as13_wrong_tools_and_arguments_are_answers_and_max_steps_stops() {
    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [
        {"tool": {"name": "nope", "input": {}}},
        {"tool": {"name": "pause_block", "input": {"workflow": "wf"}}},
        {"tool": {"name": "pause_block", "input": {"workflow": "wf", "block": 5}}},
        {"text": "đã hiểu"}]}));
    let c = chat(&r, &fake, 100_000, AssistantSettings::default());
    assert_eq!(
        c.agent.run_turn("làm đi", None, &NO).unwrap().text,
        "đã hiểu"
    );
    let results: Vec<(bool, String)> = c
        .events()
        .into_iter()
        .filter_map(|e| match e {
            E::ToolResult { ok, summary, .. } => Some((ok, summary)),
            _ => None,
        })
        .collect();
    assert_eq!(results.len(), 3);
    assert!(results.iter().all(|(ok, _)| !ok));
    assert!(
        results[0].1.contains("nope")
            && results[1].1.contains("block")
            && results[2].1.contains("block")
    );

    let looping = FakeModel::from_value(
        json!({"steps": [{"tool": {"name": "list_workflows", "input": {}}}]}),
    );
    let settings = AssistantSettings {
        max_steps: 3,
        ..Default::default()
    };
    let c = chat(&r, &looping, 100_000, settings);
    let err = c.agent.run_turn("lặp", None, &NO).unwrap_err();
    assert!(matches!(err, AgentError::MaxSteps(3)), "{err}");
    assert!(err.to_string().contains("quá số bước"));
    assert_eq!(looping.requests().len(), 3);
    assert_eq!(c.kinds().last().unwrap(), "error");
}

#[test]
fn as14_input_over_95_percent_of_the_window_stops_the_chat() {
    let r = rig();
    // Inside one turn: the first answer asks for a tool with 960 of 1000 tokens in.
    let fake = FakeModel::from_value(json!({"steps": [
        {"tool": {"name": "list_workflows", "input": {}}, "tokens_in": 960}, {"text": "x"}]}));
    let c = chat(&r, &fake, 1000, AssistantSettings::default());
    let err = c.agent.run_turn("hi", None, &NO).unwrap_err();
    assert!(matches!(err, AgentError::TooLong));
    assert_eq!(err.to_string(), "cuộc chat quá dài, mở chat mới");
    assert_eq!(fake.requests().len(), 1, "no further call");

    // Across turns: the log remembers the last answer's input.
    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [{"text": "a", "tokens_in": 960}]}));
    let c = chat(&r, &fake, 1000, AssistantSettings::default());
    c.agent.run_turn("one", None, &NO).unwrap();
    assert!(matches!(
        c.agent.run_turn("two", None, &NO),
        Err(AgentError::TooLong)
    ));
    assert_eq!(fake.requests().len(), 1);
    // Exactly 95% is allowed.
    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [{"text": "a", "tokens_in": 950}]}));
    let c = chat(&r, &fake, 1000, AssistantSettings::default());
    c.agent.run_turn("one", None, &NO).unwrap();
    c.agent.run_turn("two", None, &NO).unwrap();
}

#[test]
fn as11_a_key_typed_into_the_chat_never_reaches_the_log_or_the_model() {
    use ahw_core::assistant::Redactor;
    use std::sync::Arc;
    let r = rig();
    let fake = FakeModel::from_value(json!({"steps": [{"text": "đã nhận sk-chat-secret-42"}]}));
    let c = agent_rig::chat_with(
        &r,
        &fake,
        100_000,
        AssistantSettings::default(),
        Arc::new(Redactor::new(["sk-chat-secret-42"])),
    );
    c.agent
        .run_turn("khóa của tôi là sk-chat-secret-42", None, &NO)
        .unwrap();
    let files =
        std::fs::read_to_string(r.dir.path().join("assistant/sessions/s1/events.jsonl")).unwrap();
    assert!(!files.contains("sk-chat-secret-42"), "{files}");
    assert!(
        bodies(&fake)
            .iter()
            .all(|b| !b.contains("sk-chat-secret-42"))
    );
}

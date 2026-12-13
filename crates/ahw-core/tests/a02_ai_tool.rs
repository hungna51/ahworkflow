//! A-02 (docs/specs/G4-phong-ai-model/tests.md), provider part (T4): an
//! `anthropic` model asks for the tool `read`, then answers; the tool result is in
//! the follow-up request. Repeated for `openai`. The `AiToolCall` /
//! `AiToolResult` / `AiFinal` events come with the agent loop (T10).

#[path = "support/fake_model.rs"]
mod fake_model;

use std::time::Duration;

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::{
    Anthropic, Message, OpenAi, Provider, ProviderError, Request, ToolSpec,
};
use fake_model::{FakeModel, Recorded};
use serde_json::{Value, json};

fn def(kind: ModelKind, endpoint: &str, key_env: &str) -> ModelDef {
    ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind,
        model_id: "claude-test".into(),
        endpoint: endpoint.into(),
        key_env: key_env.into(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 200_000,
        max_parallel: 4,
    }
}

fn script() -> Value {
    json!({ "steps": [
        { "tool": { "name": "read", "input": { "path": "a.txt" } }, "tokens_in": 20, "tokens_out": 7 },
        { "text": "xong", "tokens_in": 30, "tokens_out": 2 }
    ] })
}

/// Ask, run the tool by hand, ask again: what the agent loop will do.
fn round_trip(p: &dyn Provider) -> Vec<String> {
    let mut req = Request {
        system: "bạn là trợ lý".into(),
        messages: vec![Message::User("đọc a.txt".into())],
        tools: vec![ToolSpec {
            name: "read".into(),
            description: "đọc tệp".into(),
            input_schema: json!({ "type": "object" }),
        }],
        timeout: Duration::from_secs(10),
    };
    let mut order = Vec::new();

    let r = p.complete(&req).unwrap();
    assert_eq!((r.tokens_in, r.tokens_out), (20, 7));
    assert_eq!(r.tool_calls.len(), 1);
    let call = r.tool_calls[0].clone();
    assert_eq!(call.name, "read");
    assert_eq!(call.input, json!({ "path": "a.txt" }));
    assert!(!call.id.is_empty());
    order.push("tool_call".to_owned());

    req.messages.push(Message::Assistant {
        text: r.text.clone(),
        tool_calls: r.tool_calls.clone(),
    });
    req.messages.push(Message::Tool {
        id: call.id.clone(),
        content: "nội dung".into(),
    });
    order.push("tool_result".to_owned());

    let r = p.complete(&req).unwrap();
    assert_eq!(r.text, "xong");
    assert!(r.tool_calls.is_empty());
    assert_eq!((r.tokens_in, r.tokens_out), (30, 2));
    order.push(format!("final:{}", call.id));
    order
}

fn anthropic(fake: &FakeModel) -> Anthropic {
    let env = |n: &str| (n == "FAKE_ANTHROPIC_KEY").then(|| "sk-ant-test-1".to_owned());
    Anthropic::from_def(
        &def(ModelKind::Anthropic, &fake.url, "FAKE_ANTHROPIC_KEY"),
        env,
    )
    .unwrap()
}

fn tool_id(order: &[String]) -> &str {
    order[2].strip_prefix("final:").unwrap()
}

#[test]
fn a02_01_anthropic_tool_round_trip() {
    let fake = FakeModel::from_value(script());
    let order = round_trip(&anthropic(&fake));
    assert_eq!(&order[..2], ["tool_call", "tool_result"]);
    let id = tool_id(&order);

    let reqs: Vec<Recorded> = fake.requests();
    assert_eq!(reqs.len(), 2);
    for r in &reqs {
        assert_eq!(r.path, "/v1/messages");
        assert_eq!(r.header("x-api-key"), Some("sk-ant-test-1"));
        assert!(r.header("anthropic-version").is_some());
        assert_eq!(r.header("authorization"), None);
        assert_eq!(r.body["model"], "claude-test");
        assert!(r.body["max_tokens"].as_u64().unwrap() > 0);
        assert_eq!(r.body["system"], "bạn là trợ lý");
        assert_eq!(
            r.body["tools"],
            json!([{ "name": "read", "description": "đọc tệp", "input_schema": { "type": "object" } }])
        );
    }
    assert_eq!(
        reqs[0].body["messages"],
        json!([{ "role": "user", "content": "đọc a.txt" }])
    );

    // The tool result goes back in the next call, under the id the model gave.
    let msgs = reqs[1].body["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 3);
    assert_eq!(msgs[1]["role"], "assistant");
    let uses: Vec<&Value> = msgs[1]["content"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == "tool_use")
        .collect();
    assert_eq!(
        uses,
        [&json!({ "type": "tool_use", "id": id, "name": "read", "input": { "path": "a.txt" } })]
    );
    assert_eq!(
        msgs[2],
        json!({ "role": "user", "content": [
            { "type": "tool_result", "tool_use_id": id, "content": "nội dung" }
        ] })
    );
}

#[test]
fn a02_02_openai_tool_round_trip() {
    let fake = FakeModel::from_value(script());
    let p = OpenAi::from_def(
        &def(ModelKind::OpenAi, &format!("{}/v1", fake.url), ""),
        |_| None,
    )
    .unwrap();
    let order = round_trip(&p);
    assert_eq!(&order[..2], ["tool_call", "tool_result"]);
    let id = tool_id(&order);

    let reqs = fake.requests();
    assert_eq!(reqs.len(), 2);
    let msgs = reqs[1].body["messages"].as_array().unwrap();
    assert_eq!(msgs[2]["tool_calls"][0]["id"], id);
    assert_eq!(
        msgs[3],
        json!({ "role": "tool", "tool_call_id": id, "content": "nội dung" })
    );
}

#[test]
fn a02_03_anthropic_results_of_one_turn_share_one_user_message() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "text": "ok" }] }));
    let p = anthropic(&fake);
    let call = |id: &str| ahw_core::ai::provider::ToolCall {
        id: id.into(),
        name: "read".into(),
        input: json!({}),
    };
    let req = Request {
        system: String::new(),
        messages: vec![
            Message::User("x".into()),
            Message::Assistant {
                text: String::new(),
                tool_calls: vec![call("t1"), call("t2")],
            },
            Message::Tool {
                id: "t1".into(),
                content: "a".into(),
            },
            Message::Tool {
                id: "t2".into(),
                content: "b".into(),
            },
        ],
        tools: vec![],
        timeout: Duration::from_secs(10),
    };
    p.complete(&req).unwrap();

    let body = &fake.requests()[0].body;
    assert!(body.get("system").is_none());
    assert!(body.get("tools").is_none());
    let msgs = body["messages"].as_array().unwrap();
    assert_eq!(msgs.len(), 3, "roles alternate: {msgs:?}");
    assert_eq!(
        msgs[1]["content"],
        json!([
            { "type": "tool_use", "id": "t1", "name": "read", "input": {} },
            { "type": "tool_use", "id": "t2", "name": "read", "input": {} }
        ])
    );
    assert_eq!(
        msgs[2],
        json!({ "role": "user", "content": [
            { "type": "tool_result", "tool_use_id": "t1", "content": "a" },
            { "type": "tool_result", "tool_use_id": "t2", "content": "b" }
        ] })
    );
}

#[test]
fn a02_04_anthropic_errors_and_missing_key() {
    let Err(err) = Anthropic::from_def(
        &def(ModelKind::Anthropic, "http://127.0.0.1:1", "NO_SUCH_KEY"),
        |_| None,
    ) else {
        panic!("a missing key is refused");
    };
    assert!(matches!(&err, ProviderError::MissingKey(n) if n == "NO_SUCH_KEY"));

    let fake = FakeModel::from_value(json!({ "steps": [{ "status": 500 }] }));
    let req = Request {
        system: String::new(),
        messages: vec![Message::User("x".into())],
        tools: vec![],
        timeout: Duration::from_secs(10),
    };
    let err = anthropic(&fake).complete(&req).unwrap_err();
    assert!(
        matches!(&err, ProviderError::Status { status: 500, message } if message == "internal server error"),
        "{err:?}"
    );
    assert!(!err.to_string().contains("sk-ant-test-1"));
}

#[test]
fn a02_05_anthropic_waits_on_retry_after() {
    let fake = FakeModel::from_value(json!({ "steps": [
        { "status": 429, "retry_after": 1 },
        { "text": "ok" }
    ] }));
    let req = Request {
        system: String::new(),
        messages: vec![Message::User("x".into())],
        tools: vec![],
        timeout: Duration::from_secs(10),
    };
    assert_eq!(anthropic(&fake).complete(&req).unwrap().text, "ok");
    assert_eq!(fake.requests().len(), 2);
}

//! A-01 (docs/specs/G4-phong-ai-model/tests.md), provider part (T3): an `openai`
//! model answers at once; the reply text and the scripted token counts come back,
//! and the request carries the model id, the prompt and the key. The block and
//! its `AiCall` / `AiFinal` events come with the agent loop (T10).

#[path = "support/fake_model.rs"]
mod fake_model;

use std::time::Duration;

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::{Message, OpenAi, Provider, ProviderError, Request, ToolSpec};
use fake_model::FakeModel;
use serde_json::json;

fn def(endpoint: &str, key_env: &str) -> ModelDef {
    ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind: ModelKind::OpenAi,
        model_id: "gpt-test".into(),
        endpoint: endpoint.into(),
        key_env: key_env.into(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 128_000,
        max_parallel: 4,
    }
}

fn request(prompt: &str) -> Request {
    Request {
        system: "bạn là trợ lý".into(),
        messages: vec![Message::User(prompt.into())],
        tools: vec![],
        timeout: Duration::from_secs(10),
    }
}

#[test]
fn a01_01_plain_reply_with_tokens() {
    let fake = FakeModel::from_value(
        json!({ "steps": [{ "text": "xin chào", "tokens_in": 12, "tokens_out": 3 }] }),
    );
    let env = |n: &str| (n == "FAKE_KEY").then(|| "sk-test-123".to_owned());
    let p = OpenAi::from_def(&def(&format!("{}/v1", fake.url), "FAKE_KEY"), env).unwrap();

    let r = p.complete(&request("chào")).unwrap();
    assert_eq!(r.text, "xin chào");
    assert!(r.tool_calls.is_empty());
    assert_eq!((r.tokens_in, r.tokens_out), (12, 3));

    let reqs = fake.requests();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].path, "/v1/chat/completions");
    assert_eq!(reqs[0].header("authorization"), Some("Bearer sk-test-123"));
    assert_eq!(reqs[0].body["model"], "gpt-test");
    assert_eq!(
        reqs[0].body["messages"],
        json!([
            { "role": "system", "content": "bạn là trợ lý" },
            { "role": "user", "content": "chào" }
        ])
    );
    assert!(reqs[0].body.get("tools").is_none());
}

#[test]
fn a01_02_local_endpoint_needs_no_key() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "text": "ok" }] }));
    let p = OpenAi::from_def(&def(&format!("{}/v1/", fake.url), ""), |_| None).unwrap();
    assert_eq!(p.complete(&request("x")).unwrap().text, "ok");
    assert_eq!(fake.requests()[0].path, "/v1/chat/completions");
    assert_eq!(fake.requests()[0].header("authorization"), None);
}

#[test]
fn a01_03_missing_key_names_the_variable() {
    let Err(err) = OpenAi::from_def(&def("http://127.0.0.1:1/v1", "NO_SUCH_KEY"), |_| None) else {
        panic!("a missing key is refused");
    };
    assert!(matches!(&err, ProviderError::MissingKey(n) if n == "NO_SUCH_KEY"));
    assert!(err.to_string().contains("NO_SUCH_KEY"));
}

#[test]
fn a01_04_tool_call_round_trip() {
    let fake = FakeModel::from_value(json!({ "steps": [
        { "tool": { "name": "read", "input": { "path": "a.txt" } }, "tokens_in": 5, "tokens_out": 2 },
        { "text": "xong" }
    ] }));
    let p = OpenAi::from_def(&def(&format!("{}/v1", fake.url), ""), |_| None).unwrap();
    let mut req = request("đọc a.txt");
    req.tools = vec![ToolSpec {
        name: "read".into(),
        description: "đọc tệp".into(),
        input_schema: json!({ "type": "object" }),
    }];

    let r = p.complete(&req).unwrap();
    assert_eq!(r.tool_calls.len(), 1);
    let call = &r.tool_calls[0];
    assert_eq!(call.name, "read");
    assert_eq!(call.input, json!({ "path": "a.txt" }));

    req.messages.push(Message::Assistant {
        text: r.text.clone(),
        tool_calls: r.tool_calls.clone(),
    });
    req.messages.push(Message::Tool {
        id: call.id.clone(),
        content: "nội dung".into(),
    });
    assert_eq!(p.complete(&req).unwrap().text, "xong");

    let reqs = fake.requests();
    assert_eq!(
        reqs[0].body["tools"],
        json!([{ "type": "function", "function": {
            "name": "read", "description": "đọc tệp", "parameters": { "type": "object" } } }])
    );
    let msgs = reqs[1].body["messages"].as_array().unwrap();
    assert_eq!(msgs[2]["role"], "assistant");
    assert_eq!(msgs[2]["tool_calls"][0]["id"], call.id.as_str());
    assert_eq!(msgs[2]["tool_calls"][0]["function"]["name"], "read");
    let args: serde_json::Value = serde_json::from_str(
        msgs[2]["tool_calls"][0]["function"]["arguments"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(args, json!({ "path": "a.txt" }));
    assert_eq!(
        msgs[3],
        json!({ "role": "tool", "tool_call_id": call.id, "content": "nội dung" })
    );
}

//! G4 F4 (#352): endpoint hint explains base URL and full-path input avoids double suffix.

#[path = "support/fake_model.rs"]
mod fake_model;

use std::time::Duration;

use ahw_core::ai::models::{ConnectResult, ModelDef, ModelKind, fields, test_connection};
use ahw_core::ai::provider::{Anthropic, Message, OpenAi, Provider, Request};
use ahw_core::context::Context;
use fake_model::FakeModel;
use serde_json::json;

const KEY_VAR: &str = "CARGO_MANIFEST_DIR";

fn def(kind: ModelKind, endpoint: String, key_env: &str) -> ModelDef {
    ModelDef {
        id: "m".into(),
        name: "M".into(),
        kind,
        model_id: "x".into(),
        endpoint,
        key_env: key_env.into(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 1000,
        max_parallel: 1,
    }
}

fn req() -> Request {
    Request {
        system: String::new(),
        messages: vec![Message::User("hi".into())],
        tools: vec![],
        timeout: Duration::from_secs(10),
    }
}

#[test]
fn openai_full_endpoint_does_not_double_append_chat_completions() {
    let fake = FakeModel::from_value(json!({
        "steps": [{ "text": "ok1" }, { "text": "ok2" }, { "text": "ok3" }, { "text": "ok4" }]
    }));
    let ctx = Context::new();
    let _ping = ahw_core::ai::provide_ping(&ctx);

    for ep in [
        format!("{}/v1/chat/completions", fake.url),
        format!("{}/v1/chat/completions/", fake.url),
        format!("{}/v1", fake.url),
    ] {
        let d = def(ModelKind::OpenAi, ep, "");
        let p = OpenAi::from_def(&d, |_| None).unwrap();
        assert!(p.complete(&req()).is_ok());
    }
    let ping_def = def(
        ModelKind::OpenAi,
        format!("{}/v1/chat/completions", fake.url),
        "",
    );
    assert_eq!(test_connection(&ctx, &ping_def), ConnectResult::Connected);

    let paths: Vec<String> = fake.requests().into_iter().map(|r| r.path).collect();
    assert_eq!(paths, vec!["/v1/chat/completions"; 4]);
}

#[test]
fn anthropic_full_endpoint_does_not_double_append_v1_messages() {
    let fake = FakeModel::from_value(json!({
        "steps": [{ "text": "ok1" }, { "text": "ok2" }, { "text": "ok3" }, { "text": "ok4" }]
    }));
    let ctx = Context::new();
    let _ping = ahw_core::ai::provide_ping(&ctx);
    let env = |n: &str| (n == KEY_VAR).then(|| "sk-test".to_owned());

    for ep in [
        format!("{}/v1/messages", fake.url),
        format!("{}/v1/messages/", fake.url),
        fake.url.clone(),
    ] {
        let d = def(ModelKind::Anthropic, ep, KEY_VAR);
        let p = Anthropic::from_def(&d, env).unwrap();
        assert!(p.complete(&req()).is_ok());
    }
    let ping_def = def(
        ModelKind::Anthropic,
        format!("{}/v1/messages", fake.url),
        KEY_VAR,
    );
    assert_eq!(test_connection(&ctx, &ping_def), ConnectResult::Connected);

    let paths: Vec<String> = fake.requests().into_iter().map(|r| r.path).collect();
    assert_eq!(paths, vec!["/v1/messages"; 4]);
}

#[test]
fn endpoint_field_help_explains_base_url_and_appended_paths() {
    let f = fields();
    let endpoint = f.iter().find(|f| f.key == "endpoint").expect("endpoint");
    assert!(
        endpoint.help.contains("gốc"),
        "help must clarify base URL: {}",
        endpoint.help
    );
    assert!(
        endpoint.help.contains("/chat/completions") && endpoint.help.contains("/v1/messages"),
        "help must name appended paths: {}",
        endpoint.help
    );
}

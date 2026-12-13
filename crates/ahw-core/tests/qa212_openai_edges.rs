//! QA gap for #212 (T3): a 429 without `Retry-After` does not wait; it is an
//! error at once, left to the block's retry (G1).

#[path = "support/fake_model.rs"]
mod fake_model;

use std::time::{Duration, Instant};

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::{Message, OpenAi, Provider, ProviderError, Request};
use fake_model::FakeModel;
use serde_json::json;

#[test]
fn qa212_rate_limit_without_retry_after_fails_at_once() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "status": 429 }] }));
    let def = ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind: ModelKind::OpenAi,
        model_id: "gpt-test".into(),
        endpoint: format!("{}/v1", fake.url),
        key_env: String::new(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 128_000,
        max_parallel: 4,
    };
    let req = Request {
        system: String::new(),
        messages: vec![Message::User("hi".into())],
        tools: vec![],
        timeout: Duration::from_secs(10),
    };
    let started = Instant::now();
    let err = OpenAi::from_def(&def, |_| None)
        .unwrap()
        .complete(&req)
        .unwrap_err();
    assert!(
        matches!(&err, ProviderError::Status { status: 429, message } if message.contains("rate limit")),
        "{err:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(fake.requests().len(), 1);
}

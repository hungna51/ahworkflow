//! A-07 (docs/specs/G4-phong-ai-model/tests.md), provider part (T3): a 429 with
//! `Retry-After: 1` waits 1 to 2 seconds inside the same call and then succeeds
//! (no extra retry is used); a 500 and a reply slower than the timeout are
//! errors the block's retry (G1) handles. The block-level "Lỗi, tạm dừng" after
//! the last retry comes with the agent loop (T10).

#[path = "support/fake_model.rs"]
mod fake_model;

use std::time::{Duration, Instant};

use ahw_core::ai::models::{ModelDef, ModelKind};
use ahw_core::ai::provider::{Message, OpenAi, Provider, ProviderError, Request};
use fake_model::FakeModel;
use serde_json::json;

fn provider(fake: &FakeModel) -> OpenAi {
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
    OpenAi::from_def(&def, |_| None).unwrap()
}

fn request(timeout: Duration) -> Request {
    Request {
        system: String::new(),
        messages: vec![Message::User("hi".into())],
        tools: vec![],
        timeout,
    }
}

#[test]
fn a07_01_rate_limit_waits_retry_after_then_succeeds() {
    let fake = FakeModel::from_value(json!({ "steps": [
        { "status": 429, "retry_after": 1 },
        { "text": "xong", "tokens_in": 4, "tokens_out": 1 }
    ] }));
    let started = Instant::now();
    let r = provider(&fake)
        .complete(&request(Duration::from_secs(10)))
        .unwrap();
    let waited = started.elapsed();
    assert_eq!(r.text, "xong");
    assert!(
        waited >= Duration::from_secs(1) && waited < Duration::from_secs(2),
        "{waited:?}"
    );
    assert_eq!(fake.requests().len(), 2);
}

#[test]
fn a07_02_rate_limit_longer_than_timeout_is_an_error() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "status": 429, "retry_after": 30 }] }));
    let started = Instant::now();
    let err = provider(&fake)
        .complete(&request(Duration::from_secs(2)))
        .unwrap_err();
    assert!(
        matches!(err, ProviderError::Status { status: 429, .. }),
        "{err:?}"
    );
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn a07_03_server_error_is_an_error() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "status": 500 }] }));
    let err = provider(&fake)
        .complete(&request(Duration::from_secs(10)))
        .unwrap_err();
    assert!(
        matches!(&err, ProviderError::Status { status: 500, message } if message.contains("internal server error")),
        "{err:?}"
    );
    assert_eq!(fake.requests().len(), 1);
}

#[test]
fn a07_04_slow_reply_times_out() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "delay_ms": 3000, "text": "muộn" }] }));
    let started = Instant::now();
    let err = provider(&fake)
        .complete(&request(Duration::from_millis(500)))
        .unwrap_err();
    assert!(matches!(err, ProviderError::Timeout), "{err:?}");
    assert!(started.elapsed() < Duration::from_secs(2));
}

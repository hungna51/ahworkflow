//! Issue #267: "Thử kết nối" in the real app. The context is built the way the app and
//! `ahw` build it (`ai::provide_ping`), with no ping injected by hand, and the model is
//! the local fake server, so no test reaches a real provider.

#[path = "support/fake_model.rs"]
mod fake_model;

use ahw_core::ai::models::{ConnectResult, ModelDef, ModelKind, test_connection};
use ahw_core::context::Context;
use fake_model::FakeModel;
use serde_json::json;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
// `unsafe_code` is forbidden, so the test cannot set a variable; cargo sets this one
// for every test run, and its value plays the key.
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

fn connect(def: &ModelDef) -> ConnectResult {
    let ctx = Context::new();
    let _ping = ahw_core::ai::provide_ping(&ctx);
    test_connection(&ctx, def)
}

#[test]
fn openai_and_anthropic_answer_so_it_connects() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "text": "ok" }] }));
    let openai = def(ModelKind::OpenAi, format!("{}/v1", fake.url), "");
    assert_eq!(connect(&openai), ConnectResult::Connected);
    let anthropic = def(ModelKind::Anthropic, fake.url.clone(), KEY_VAR);
    assert_eq!(connect(&anthropic), ConnectResult::Connected);
    let sent = fake.requests();
    assert_eq!(sent.len(), 2, "one short request per test");
    assert!(sent.iter().all(|r| r.body["tools"].is_null()), "no tools");
}

#[test]
fn a_cli_model_that_answers_connects_and_one_that_fails_says_why() {
    let ok = def(ModelKind::Cli, format!("\"{PLUGIN}\" cli plain"), "");
    assert_eq!(connect(&ok), ConnectResult::Connected);
    let bad = def(ModelKind::Cli, format!("\"{PLUGIN}\" cli fail"), "");
    assert!(matches!(connect(&bad), ConnectResult::Failed(_)));
}

#[test]
fn a_401_that_echoes_the_key_fails_without_the_key() {
    let key = std::env::var(KEY_VAR).expect("cargo sets CARGO_MANIFEST_DIR");
    let fake = FakeModel::from_value(json!({ "steps": [{ "status": 401 }] }));
    for d in [
        def(ModelKind::OpenAi, format!("{}/v1", fake.url), KEY_VAR),
        def(ModelKind::Anthropic, fake.url.clone(), KEY_VAR),
    ] {
        let r = connect(&d);
        let ConnectResult::Failed(reason) = r else {
            panic!("expected a failure, got {r:?}");
        };
        assert!(reason.contains("401"), "{reason}");
        assert!(!reason.contains(&key), "{reason}");
    }
    // The fake did get the key, so the reason was redacted, not empty.
    assert!(fake.requests().iter().all(|r| {
        let auth = r.header("x-api-key").or(r.header("authorization"));
        auth.is_some_and(|v| v.contains(&key))
    }));
}

#[test]
fn a_missing_variable_is_named_and_nothing_is_sent() {
    let fake = FakeModel::from_value(json!({ "steps": [{ "text": "ok" }] }));
    let var = "AHW_I267_NEVER_SET";
    let d = def(ModelKind::OpenAi, format!("{}/v1", fake.url), var);
    assert_eq!(connect(&d), ConnectResult::MissingEnv(var.to_owned()));
    assert!(fake.requests().is_empty());
}

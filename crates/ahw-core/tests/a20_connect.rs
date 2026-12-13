//! A-20 (core half): "Thử kết nối" reports one of three results, and the form
//! of a model is described by `ConfigField`s like any block config.

use std::sync::Arc;

use ahw_core::ai::models::{
    ConnectResult, ModelDef, ModelKind, Ping, blank, fields, from_value, test_connection_with,
    to_value,
};
use ahw_core::registry::FieldKind;

fn def() -> ModelDef {
    ModelDef {
        id: "m".to_owned(),
        name: "M".to_owned(),
        kind: ModelKind::OpenAi,
        model_id: "x".to_owned(),
        endpoint: String::new(),
        key_env: "AHW_TEST_KEY".to_owned(),
        price_in: 1.0,
        price_out: 2.0,
        context_tokens: 1000,
        max_parallel: 2,
    }
}

fn ping(result: Result<(), String>) -> Ping {
    Arc::new(move |_| result.clone())
}

#[test]
fn a20_01_success() {
    let env = |_: &str| Some("secret-value".to_owned());
    let ok = ping(Ok(()));
    assert_eq!(
        test_connection_with(&def(), env, Some(&ok)),
        ConnectResult::Connected
    );
}

#[test]
fn a20_02_an_auth_error_comes_back_with_its_reason_and_never_the_key() {
    let env = |_: &str| Some("secret-value".to_owned());
    // A provider that echoes the key in its error must not leak it.
    let bad = ping(Err("401 invalid key secret-value".to_owned()));
    let r = test_connection_with(&def(), env, Some(&bad));
    let ConnectResult::Failed(reason) = r else {
        panic!("expected a failure, got {r:?}");
    };
    assert!(reason.contains("401"), "{reason}");
    assert!(!reason.contains("secret-value"), "{reason}");
}

#[test]
fn a20_03_a_missing_variable_is_named_and_nothing_is_sent() {
    let env = |_: &str| None;
    let never: Ping = Arc::new(|_| panic!("must not call the provider without a key"));
    assert_eq!(
        test_connection_with(&def(), env, Some(&never)),
        ConnectResult::MissingEnv("AHW_TEST_KEY".to_owned())
    );
    // An empty value counts as missing too.
    let empty = |_: &str| Some(String::new());
    assert!(matches!(
        test_connection_with(&def(), empty, Some(&never)),
        ConnectResult::MissingEnv(_)
    ));
}

#[test]
fn a20_04_a_model_without_a_key_variable_needs_none() {
    let local = ModelDef {
        key_env: String::new(),
        ..def()
    };
    let ok = ping(Ok(()));
    assert_eq!(
        test_connection_with(&local, |_: &str| None, Some(&ok)),
        ConnectResult::Connected
    );
}

#[test]
fn a20_05_with_no_provider_yet_it_says_so() {
    let r = test_connection_with(&def(), |_: &str| Some("v".to_owned()), None);
    assert!(matches!(r, ConnectResult::Failed(_)), "{r:?}");
}

#[test]
fn a20_06_the_form_is_described_by_config_fields() {
    let f = fields();
    let keys: Vec<&str> = f.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "id",
            "name",
            "kind",
            "model_id",
            "endpoint",
            "key_env",
            "price_in",
            "price_out",
            "context_tokens",
            "max_parallel"
        ]
    );
    let kind = |k: &str| f.iter().find(|f| f.key == k).unwrap().kind.clone();
    assert!(matches!(kind("kind"), FieldKind::Choice(o) if o == ["openai", "anthropic", "cli"]));
    assert_eq!(kind("price_in"), FieldKind::Number);
    assert_eq!(kind("max_parallel"), FieldKind::Number);
    for field in &f {
        // A Vietnamese label and help, like the block config fields.
        assert!(
            !field.label.is_ascii() || field.label.len() > 2,
            "{}",
            field.key
        );
        assert!(!field.help.is_empty(), "{}", field.key);
    }
    // A model survives the trip to and from the form's json.
    assert_eq!(from_value(&to_value(&def())).unwrap(), def());
    assert!(from_value(&to_value(&blank())).is_ok());
    assert!(from_value(&serde_json::json!({"id": 5})).is_err());
}

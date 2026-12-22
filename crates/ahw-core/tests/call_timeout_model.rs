//! `call_timeout_s` of a model: the longest one call may take, set per model (default: none).

use ahw_core::ai::models::ModelOptions;

#[test]
fn call_timeout_is_read_from_options_and_defaults_to_none() {
    let set: ModelOptions = serde_json::from_str(r#"{ "call_timeout_s": 1800 }"#).unwrap();
    assert_eq!(set.call_timeout_s, Some(1800));
    let unset: ModelOptions = serde_json::from_str("{}").unwrap();
    assert_eq!(unset.call_timeout_s, None);
    // An unset value is not written back, so older option files stay as they are.
    assert!(!serde_json::to_string(&unset).unwrap().contains("call_timeout_s"));
}

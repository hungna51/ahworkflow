//! QA gap tests for V1: defaults must not leak into files rewritten by the app.

use ahw_core::model::Workflow;
use serde_json::{Value, json};

fn old_style() -> Value {
    json!({
        "schema_version": 1,
        "blocks": [
            { "id": "a", "kind": "manual_input", "outputs": [{ "name": "out", "type": "text" }] },
            { "id": "b", "kind": "write_files", "inputs": [{ "name": "in", "type": "text" }] }
        ],
        "wires": [{ "from": "a.out", "to": "b.in" }]
    })
}

#[test]
fn defaults_are_not_written_back() {
    let wf = Workflow::from_json(&old_style().to_string()).unwrap();
    let out = serde_json::to_value(&wf).unwrap();
    for key in ["name", "description", "revision"] {
        assert!(out.get(key).is_none(), "workflow key {key} leaked");
    }
    for key in ["title", "description"] {
        assert!(
            out["blocks"][0].get(key).is_none(),
            "block key {key} leaked"
        );
    }
    assert!(out["wires"][0].get("color").is_none(), "wire color leaked");
}

#[test]
fn revision_keeps_u64_max_through_round_trip() {
    let mut v = old_style();
    v["revision"] = json!(u64::MAX);
    let wf = Workflow::from_json(&v.to_string()).unwrap();
    assert_eq!(wf.revision, u64::MAX);
    let out = serde_json::to_value(&wf).unwrap();
    assert_eq!(out["revision"], json!(u64::MAX));
}

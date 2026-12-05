//! QA edge cases for T2 beyond the locked `t2_model.rs`.

use ahw_core::WORKFLOW_SCHEMA_VERSION;
use ahw_core::model::{ModelError, Workflow};
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

fn check(v: &Value) -> Result<Workflow, ModelError> {
    let wf = Workflow::from_json(&v.to_string())?;
    wf.validate(&PortTypes::default())?;
    Ok(wf)
}

#[test]
fn self_loop_is_a_cycle_of_one_block() {
    let v = json!({
        "schema_version": WORKFLOW_SCHEMA_VERSION,
        "blocks": [{ "id": "a", "kind": "k",
            "inputs": [{ "name": "i", "type": "text" }],
            "outputs": [{ "name": "o", "type": "text" }] }],
        "wires": [{ "from": "a.o", "to": "a.i" }]
    });
    let ModelError::Cycle(blocks) = check(&v).unwrap_err() else {
        panic!("expected cycle");
    };
    assert_eq!(blocks, ["a"]);
}

#[test]
fn unknown_source_block_or_input_used_as_source_rejected() {
    let base = json!({
        "schema_version": WORKFLOW_SCHEMA_VERSION,
        "blocks": [
            { "id": "a", "kind": "k", "outputs": [{ "name": "o", "type": "text" }] },
            { "id": "b", "kind": "k", "inputs": [{ "name": "i", "type": "text" }] }
        ],
        "wires": [{ "from": "a.o", "to": "b.i" }]
    });
    assert!(check(&base).is_ok());

    let mut v = base.clone();
    v["wires"][0]["from"] = json!("ghost.o");
    let msg = check(&v).unwrap_err().to_string();
    assert!(msg.contains("ghost"), "{msg}");

    // An input port is not a wire source.
    let mut v = base.clone();
    v["wires"][0]["from"] = json!("b.i");
    let msg = check(&v).unwrap_err().to_string();
    assert!(msg.contains("output port `i`"), "{msg}");
}

#[test]
fn cli_reports_malformed_json_and_missing_file() {
    let tmp = tempfile::tempdir().unwrap();
    let run = |p: &std::path::Path| {
        std::process::Command::new(env!("CARGO_BIN_EXE_ahw"))
            .arg("validate")
            .arg(p)
            .output()
            .unwrap()
    };
    let missing = run(&tmp.path().join("nope"));
    assert!(!missing.status.success());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("cannot read"));

    let f = tmp.path().join("workflow.json");
    std::fs::write(&f, "{ not json").unwrap();
    let bad = run(&f);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("invalid workflow.json"));
}

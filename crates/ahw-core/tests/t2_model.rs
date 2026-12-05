use std::process::Command;

use ahw_core::WORKFLOW_SCHEMA_VERSION;
use ahw_core::model::{ModelError, Position, Workflow};
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

/// a(text) -> b(text) -> c, positions and config included.
fn valid() -> Value {
    json!({
        "schema_version": WORKFLOW_SCHEMA_VERSION,
        "blocks": [
            { "id": "a", "kind": "manual_input", "position": { "x": 10.0, "y": 20.0 },
              "outputs": [{ "name": "out", "type": "text" }] },
            { "id": "b", "kind": "process", "position": { "x": 200.0, "y": 20.0 },
              "inputs": [{ "name": "in", "type": "text" }],
              "outputs": [{ "name": "img", "type": "image" }],
              "config": { "retry": 2 } },
            { "id": "c", "kind": "write_files", "position": { "x": 400.0, "y": 20.0 },
              "inputs": [{ "name": "in", "type": "file" }] }
        ],
        "wires": [
            { "from": "a.out", "to": "b.in" },
            { "from": "b.img", "to": "c.in" }
        ]
    })
}

fn check(v: &Value) -> Result<Workflow, ModelError> {
    let wf = Workflow::from_json(&v.to_string())?;
    wf.validate(&PortTypes::default())?;
    Ok(wf)
}

#[test]
fn t2_01_valid_workflow_loads_faithfully() {
    let wf = check(&valid()).unwrap();
    assert_eq!(wf.blocks.len(), 3);
    let b = &wf.blocks[1];
    assert_eq!(b.id, "b");
    assert_eq!(b.kind, "process");
    assert_eq!(b.position, Position { x: 200.0, y: 20.0 });
    assert_eq!(b.inputs[0].name, "in");
    assert_eq!(b.inputs[0].port_type, "text");
    assert_eq!(b.outputs[0].port_type, "image");
    assert_eq!(b.config, json!({ "retry": 2 }));
    assert_eq!(wf.wires.len(), 2);
    assert_eq!(wf.wires[1].from, "b.img");
    assert_eq!(wf.wires[1].to, "c.in");
    // Round-trip keeps everything.
    let again = Workflow::from_json(&serde_json::to_string(&wf).unwrap()).unwrap();
    assert_eq!(again, wf);
}

#[test]
fn t2_02_wrong_type_wire_rejected() {
    let mut v = valid();
    v["blocks"][2]["inputs"][0]["type"] = json!("folder");
    let msg = check(&v).unwrap_err().to_string();
    assert!(msg.contains("b.img -> c.in"), "{msg}");
    assert!(msg.contains("image") && msg.contains("folder"), "{msg}");
}

#[test]
fn t2_03_cycle_rejected_naming_blocks() {
    let mut v = valid();
    v["blocks"][0]["inputs"] = json!([{ "name": "back", "type": "file" }]);
    v["blocks"][2]["outputs"] = json!([{ "name": "out", "type": "file" }]);
    v["wires"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "from": "c.out", "to": "a.back" }));
    let err = check(&v).unwrap_err();
    assert!(matches!(err, ModelError::Cycle(_)), "{err}");
    let msg = err.to_string();
    for b in ["a", "b", "c"] {
        assert!(msg.contains(&format!("`{b}`")), "{msg}");
    }
}

#[test]
fn t2_03_cycle_lists_only_blocks_in_the_loop() {
    // a -> b <-> c : `a` feeds the loop but is not in it.
    let v = json!({
        "schema_version": 1,
        "blocks": [
            { "id": "a", "kind": "k", "outputs": [{ "name": "o", "type": "text" }] },
            { "id": "b", "kind": "k", "inputs": [{ "name": "i", "type": "text" }, { "name": "j", "type": "text" }],
              "outputs": [{ "name": "o", "type": "text" }] },
            { "id": "c", "kind": "k", "inputs": [{ "name": "i", "type": "text" }],
              "outputs": [{ "name": "o", "type": "text" }] }
        ],
        "wires": [
            { "from": "a.o", "to": "b.i" },
            { "from": "b.o", "to": "c.i" },
            { "from": "c.o", "to": "b.j" }
        ]
    });
    let ModelError::Cycle(blocks) = check(&v).unwrap_err() else {
        panic!("expected cycle");
    };
    let mut blocks = blocks;
    blocks.sort();
    assert_eq!(blocks, ["b", "c"]);
}

#[test]
fn t2_04_missing_block_or_port_rejected_naming_it() {
    let mut v = valid();
    v["wires"][0]["to"] = json!("nope.in");
    let msg = check(&v).unwrap_err().to_string();
    assert!(msg.contains("nope"), "{msg}");

    let mut v = valid();
    v["wires"][0]["to"] = json!("b.missing");
    let msg = check(&v).unwrap_err().to_string();
    assert!(msg.contains("missing"), "{msg}");

    // An output port used as a wire target does not count as an input.
    let mut v = valid();
    v["wires"][0]["to"] = json!("b.img");
    let msg = check(&v).unwrap_err().to_string();
    assert!(msg.contains("img"), "{msg}");
}

#[test]
fn t2_05_schema_version_newer_rejected_equal_accepted() {
    let mut v = valid();
    v["schema_version"] = json!(WORKFLOW_SCHEMA_VERSION + 1);
    // Rejected even when the rest would not parse under this engine.
    v["blocks"] = json!("future format");
    let err = Workflow::from_json(&v.to_string()).unwrap_err();
    assert!(matches!(err, ModelError::NewerSchema { .. }), "{err}");

    assert!(check(&valid()).is_ok());
}

fn ahw(dir: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ahw"))
        .arg("validate")
        .arg(dir)
        .output()
        .unwrap()
}

#[test]
fn t2_06_cli_validate_exit_codes() {
    let tmp = tempfile::tempdir().unwrap();
    let wf = tmp.path().join("wf");
    std::fs::create_dir(&wf).unwrap();
    std::fs::write(wf.join("workflow.json"), valid().to_string()).unwrap();
    let ok = ahw(&wf);
    assert!(ok.status.success(), "{ok:?}");

    let mut bad = valid();
    bad["wires"][0]["to"] = json!("nope.in");
    std::fs::write(wf.join("workflow.json"), bad.to_string()).unwrap();
    let out = ahw(&wf);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("nope"), "{err}");
}

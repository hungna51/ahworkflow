use std::path::Path;

use ahw_core::WORKFLOW_SCHEMA_VERSION;
use ahw_core::model::Workflow;
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

fn old_style() -> Value {
    json!({
        "schema_version": WORKFLOW_SCHEMA_VERSION,
        "blocks": [
            { "id": "a", "kind": "manual_input", "outputs": [{ "name": "out", "type": "text" }] },
            { "id": "b", "kind": "write_files", "inputs": [{ "name": "in", "type": "text" }] }
        ],
        "wires": [{ "from": "a.out", "to": "b.in" }]
    })
}

#[test]
fn v1_01_old_workflow_reads_with_defaults() {
    let wf = Workflow::from_json(&old_style().to_string()).unwrap();
    assert_eq!(wf.name, "");
    assert_eq!(wf.description, "");
    assert_eq!(wf.revision, 0);
    assert!(
        wf.blocks
            .iter()
            .all(|b| b.title.is_empty() && b.description.is_empty())
    );
    assert_eq!(wf.wires[0].color, "");
}

#[test]
fn v1_02_new_fields_round_trip() {
    let mut v = old_style();
    v["name"] = json!("Đổi tên ảnh");
    v["description"] = json!("Mô tả luồng");
    v["revision"] = json!(7);
    v["blocks"][0]["title"] = json!("Nhập tay");
    v["blocks"][0]["description"] = json!("Khối đầu");
    v["wires"][0]["color"] = json!("#ff8800");
    let wf = Workflow::from_json(&v.to_string()).unwrap();
    assert_eq!(wf.name, "Đổi tên ảnh");
    assert_eq!(wf.description, "Mô tả luồng");
    assert_eq!(wf.revision, 7);
    assert_eq!(wf.blocks[0].title, "Nhập tay");
    assert_eq!(wf.blocks[0].description, "Khối đầu");
    assert_eq!(wf.wires[0].color, "#ff8800");

    let again = Workflow::from_json(&serde_json::to_string(&wf).unwrap()).unwrap();
    assert_eq!(again, wf);
}

#[test]
fn v1_03_unknown_fields_are_ignored_and_schema_stays_1() {
    let mut v = old_style();
    v["future_flag"] = json!(true);
    v["blocks"][0]["badge"] = json!("new");
    v["wires"][0]["curve"] = json!("smooth");
    let wf = Workflow::from_json(&v.to_string()).unwrap();
    let out: Value = serde_json::to_value(&wf).unwrap();
    assert_eq!(out["schema_version"], json!(1));
    assert_eq!(WORKFLOW_SCHEMA_VERSION, 1);
}

#[test]
fn v1_04_examples_still_validate() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    for name in [
        "1-chain",
        "2-if",
        "3-merge-branch",
        "4-split-gather",
        "5-broken",
    ] {
        let wf = Workflow::load(&root.join(name)).unwrap();
        wf.validate(&PortTypes::default()).unwrap();
    }
}

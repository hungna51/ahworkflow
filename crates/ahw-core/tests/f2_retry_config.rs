//! G4 F2 (#350): `retry` config field for `ai` and `process` blocks, while
//! keeping old workflows without `retry` valid.

use std::fs;

use ahw_core::command::{Command, Editor};
use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::model::Position;
use ahw_core::registry::{self, FieldKind, validate_config};
use ahw_core::types::PortTypes;
use serde_json::{Map, json};

#[test]
fn f2_ai_type_has_retry_field_with_zero_default_and_vietnamese_label() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let _ai = registry::register_ai(&ctx).unwrap();
    let ty = registry::get(&ctx, "ai").unwrap();
    let fields = ty.fields();
    let retry = fields
        .iter()
        .find(|f| f.key == "retry")
        .expect("ai must expose a `retry` ConfigField");
    assert_eq!(retry.kind, FieldKind::Number);
    assert_eq!(retry.default, json!(0));
    assert!(!retry.required);
    assert!(!retry.label.is_empty() && retry.label != "retry" && !retry.label.is_ascii());
    assert!(!retry.help.is_empty());

    let mut cfg: Map<String, serde_json::Value> = Map::new();
    cfg.insert("model".into(), json!("m1"));
    cfg.insert("prompt".into(), json!("hello"));
    cfg.insert("retry".into(), json!("abc"));
    assert_eq!(validate_config(&fields, &cfg).unwrap_err().key, "retry");

    cfg.insert("retry".into(), json!(2));
    assert!(validate_config(&fields, &cfg).is_ok());

    cfg.remove("retry");
    assert!(validate_config(&fields, &cfg).is_ok());
}

#[test]
fn f2_process_set_block_config_writes_and_validates_retry() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(
        tmp.path().join("workflow.json"),
        r#"{
            "schema_version": 1,
            "blocks": [
                { "id": "old-proc", "kind": "process", "config": { "command": ["echo", "hi"] } },
                { "id": "old-ai", "kind": "ai", "config": { "model": "m1", "prompt": "p" } }
            ]
        }"#,
    )
    .unwrap();

    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let _ai = registry::register_ai(&ctx).unwrap();

    // Old workflows without `retry` open and validate cleanly in Engine and Editor.
    Engine::open(tmp.path()).unwrap();
    let mut ed = Editor::open(tmp.path(), ctx, PortTypes::default()).unwrap();

    // Invalid non-number retry on `process` is refused before touching workflow.json.
    let err = ed
        .apply(Command::SetBlockConfig {
            id: "old-proc".to_owned(),
            config: json!({ "command": ["echo", "hi"], "retry": "abc" }),
        })
        .unwrap_err();
    assert!(err.to_string().contains("retry"), "{err}");

    // Setting retry on `process` and `ai` writes `retry` into workflow.json.
    for id in ["old-proc", "old-ai"] {
        let mut config = ed
            .workflow()
            .blocks
            .iter()
            .find(|b| b.id == id)
            .unwrap()
            .config
            .as_object()
            .unwrap()
            .clone();
        config.insert("retry".to_owned(), json!(2));
        ed.apply(Command::SetBlockConfig {
            id: id.to_owned(),
            config: serde_json::Value::Object(config),
        })
        .unwrap();
    }

    ed.apply(Command::AddBlock {
        kind: "ai".to_owned(),
        position: Position::default(),
    })
    .unwrap();
    let added_ai = ed.workflow().blocks.last().unwrap();
    assert_eq!(added_ai.config["retry"], json!(0));

    let saved: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(tmp.path().join("workflow.json")).unwrap())
            .unwrap();
    assert_eq!(saved["blocks"][0]["config"]["retry"], json!(2));
    assert_eq!(saved["blocks"][1]["config"]["retry"], json!(2));
    Engine::open(tmp.path()).unwrap();
}

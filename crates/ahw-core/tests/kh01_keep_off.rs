//! KH-01, KH-02 (docs/specs/G12-giu-am-hoi-thoai-ai/tests.md, B1): a module `ai` that does not
//! keep (no `keep` cell, or no key) sends the model exactly what it sent before G12, and the
//! new config cells have the defaults of KH-02.

#[path = "support/fake_model.rs"]
mod fake_model;
#[path = "support/keep_rig.rs"]
mod keep_rig;

use std::fs;

use ahw_core::ai::models::ModelKind;
use ahw_core::command::{Command, Editor};
use ahw_core::context::Context;
use ahw_core::model::Position;
use ahw_core::registry;
use ahw_core::types::PortTypes;
use keep_rig::Kr;
use serde_json::{Value, json};

/// Two jobs, each: ask for the tool `read`, then answer.
fn script() -> Value {
    json!({ "steps": [
        { "tool": { "name": "read", "input": { "x": 1 } }, "tokens_in": 5, "tokens_out": 2 },
        { "text": "xong", "tokens_in": 9, "tokens_out": 3 },
        { "tool": { "name": "read", "input": { "x": 1 } }, "tokens_in": 5, "tokens_out": 2 },
        { "text": "xong", "tokens_in": 9, "tokens_out": 3 }
    ] })
}

fn expected(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/data/kh01_{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// The bodies of the four requests when the module config is `over` on the base config.
fn run(kind: ModelKind, over: Value) -> (Vec<Value>, Kr) {
    let kr = Kr::new(kind, script(), &[("ai1", over)]);
    for text in ["một", "hai"] {
        let job = kr.go(text);
        assert!(
            !kr.kinds(&job).contains(&"ai_keep".to_owned()),
            "{:?}",
            kr.kinds(&job)
        );
    }
    let bodies = kr.bodies();
    (bodies, kr)
}

#[test]
fn kh01_without_the_keep_cell_the_requests_are_as_before_g12() {
    for (name, kind) in [
        ("anthropic", ModelKind::Anthropic),
        ("openai", ModelKind::OpenAi),
    ] {
        let (bodies, kr) = run(kind, json!({ "keep": null, "keep_key": null }));
        assert_eq!(bodies, expected(name), "{name}");
        assert!(!kr.wf().join("state/conversations").exists());
    }
}

#[test]
fn kh02_keep_on_with_an_empty_key_is_the_same() {
    for (name, kind) in [
        ("anthropic", ModelKind::Anthropic),
        ("openai", ModelKind::OpenAi),
    ] {
        let (bodies, kr) = run(kind, json!({ "keep": true, "keep_key": "" }));
        assert_eq!(bodies, expected(name), "{name}");
        assert!(!kr.wf().join("state/conversations").exists());
    }
}

#[test]
fn kh02_a_new_ai_module_has_the_defaults() {
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_ai(&ctx).unwrap());
    let dir = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "name": "t", "blocks": [], "wires": [] });
    fs::write(dir.path().join("workflow.json"), wf.to_string()).unwrap();
    let mut ed = Editor::open(dir.path(), ctx.clone(), PortTypes::default()).unwrap();
    ed.apply(Command::AddBlock {
        kind: "ai".into(),
        position: Position { x: 0.0, y: 0.0 },
    })
    .unwrap();
    let config = ed.workflow().blocks[0].config.clone();
    assert_eq!(config["keep"], json!(false));
    assert_eq!(config["keep_hours"], json!(8));
    assert_eq!(config["keepwarm"], json!(false));
    assert_eq!(config["keepwarm_cap_usd"], json!(0.5));
    assert_eq!(config["keepwarm_breakeven"], json!(true));
    // `Engine::config` refuses an empty value, so the key cell cannot have a default.
    assert!(config.get("keep_key").is_none(), "{config}");
    assert!(
        !registry::get(&ctx, "ai")
            .unwrap()
            .config
            .contains_key("keep_key")
    );
}

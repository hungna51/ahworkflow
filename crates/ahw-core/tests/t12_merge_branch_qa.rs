//! QA edge cases for T12: default mode, and other blocks keep running on partial input.

use std::fs;
use std::sync::Arc;

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use serde_json::{Map, json};

fn port(n: &str) -> serde_json::Value {
    json!({ "name": n, "type": "json" })
}

fn two_port_workflow(kind: &str, config: serde_json::Value) -> serde_json::Value {
    json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [port("text")] },
        { "id": "m", "kind": kind, "config": config,
          "inputs": [port("a"), port("b")], "outputs": [port("out")] },
    ], "wires": [{ "from": "a.text", "to": "m.a" }]})
}

#[test]
fn merge_without_mode_defaults_to_branch_and_waits() {
    let tmp = tempfile::tempdir().unwrap();
    let wf = two_port_workflow("merge", json!({}));
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let engine = Engine::new(tmp.path(), ctx).unwrap();
    engine.trigger("a", Some("x"), None).unwrap();
    engine.step().unwrap(); // a runs; only port `a` has data
    assert!(
        Queue::open(tmp.path(), "m")
            .unwrap()
            .jobs()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn other_block_kind_runs_on_partial_input() {
    let tmp = tempfile::tempdir().unwrap();
    let wf = two_port_workflow("join", json!({}));
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "join".to_owned(),
                inputs: vec![Port::new("a", "json"), Port::new("b", "json")],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::new())),
            },
        )
        .unwrap(),
    );
    let engine = Engine::new(tmp.path(), ctx).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    engine.step().unwrap();
    assert_eq!(Queue::open(tmp.path(), "m").unwrap().jobs().unwrap(), [job]);
}

//! T12: `merge` in branch mode runs only when every input port has data.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use serde_json::{Map, Value, json};

/// Replaces its input with a fixed text, so the two merge ports differ.
fn tag() -> BlockType {
    BlockType {
        kind: "tag".to_owned(),
        inputs: vec![Port::new("text", "json")],
        outputs: vec![Port::new("text", "json")],
        config: Map::new(),
        run: Arc::new(|_| Ok(Map::from_iter([("text".to_owned(), json!("from-tag"))]))),
    }
}

/// `a` feeds `m.b` directly and `m.a` through a block that needs one more
/// step, so the merge sees its ports arrive one after the other.
fn setup() -> (tempfile::TempDir, Engine, String, Vec<Registration>) {
    let port = |n: &str| json!({ "name": n, "type": "json" });
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [port("text")] },
        { "id": "t", "kind": "tag", "inputs": [port("text")], "outputs": [port("text")] },
        { "id": "m", "kind": "merge", "config": { "mode": "branch" },
          "inputs": [port("a"), port("b")], "outputs": [port("out")] },
    ], "wires": [
        { "from": "a.text", "to": "t.text" },
        { "from": "a.text", "to": "m.b" },
        { "from": "t.text", "to": "m.a" },
    ]});
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register(&ctx, tag()).unwrap());
    let engine = Engine::new(tmp.path(), ctx).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    (tmp, engine, job, regs) // regs: dropping them unregisters the types
}

fn merge_ws(wf: &Path, job: &str) -> PathBuf {
    wf.join("workspaces").join("m").join(job)
}

#[test]
fn t12_01_merge_waits_for_every_port() {
    let (tmp, engine, job, _regs) = setup();
    let wf = tmp.path();
    let queued = || Queue::open(wf, "m").unwrap().jobs().unwrap();

    assert_eq!(engine.step().unwrap(), 1); // a runs; only port b has data
    assert!(merge_ws(wf, &job).join("in/b").exists());
    assert!(queued().is_empty());

    assert_eq!(engine.step().unwrap(), 1); // t runs; both ports have data
    assert_eq!(queued(), std::slice::from_ref(&job));
    assert!(!merge_ws(wf, &job).join("done.json").exists());

    assert_eq!(engine.step().unwrap(), 1); // m runs
    assert!(merge_ws(wf, &job).join("done.json").exists());
}

#[test]
fn t12_02_result_holds_each_port_under_its_own_name() {
    let (tmp, engine, job, _regs) = setup();
    for _ in 0..3 {
        engine.step().unwrap();
    }
    let out = fs::read(merge_ws(tmp.path(), &job).join("out/out/value.json")).unwrap();
    let out: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(out, json!({ "a": "from-tag", "b": "x" }));
}

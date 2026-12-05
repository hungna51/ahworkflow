//! QA gap tests for V8: child jobs of a split stay on the parent's revision
//! when the workflow is edited while they wait, and a job still reads its
//! revision from a snapshot that no edit ever wrote.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use ahw_core::command::{Command as C, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::types::PortTypes;
use serde_json::{Map, Value, json};

fn port(n: &str, ty: &str) -> Value {
    json!({ "name": n, "type": ty })
}

/// Outputs its own `tag` config, so the output says which config ran.
fn tag() -> BlockType {
    BlockType {
        kind: "tag".to_owned(),
        inputs: vec![Port::new("in", "json")],
        outputs: vec![Port::new("out", "json")],
        config: Map::from_iter([("tag".to_owned(), json!("default"))]),
        run: Arc::new(|input| {
            let tag = input.config.get("tag").cloned().unwrap_or(Value::Null);
            Ok(Map::from_iter([("out".to_owned(), tag)]))
        }),
    }
}

fn regs(ctx: &Context) -> Vec<Registration> {
    let mut regs = registry::register_builtins(ctx).unwrap();
    regs.push(registry::register(ctx, tag()).unwrap());
    regs
}

fn drain(engine: &Engine) {
    while engine.step().unwrap() > 0 {}
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// `src -> s (split) -> p (tag) -> m (merge, gather)`, written at revision 1.
fn write_split_workflow(dir: &Path) {
    let wf = json!({ "schema_version": 1, "revision": 1,
        "blocks": [
            { "id": "src", "kind": "manual_input", "outputs": [port("text", "json")] },
            { "id": "s", "kind": "split",
              "inputs": [port("in", "json")], "outputs": [port("item", "json")] },
            { "id": "p", "kind": "tag", "config": { "tag": "old" },
              "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
            { "id": "m", "kind": "merge", "config": { "mode": "gather" },
              "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
        ],
        "wires": [
            { "from": "src.text", "to": "s.in" },
            { "from": "s.item", "to": "p.in" },
            { "from": "p.out", "to": "m.in" },
        ] });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
}

#[test]
fn v8_qa_01_split_children_and_gather_keep_the_parent_revision() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_split_workflow(dir);
    let job = {
        let ctx = Context::new();
        let _regs = regs(&ctx);
        let eng = Engine::new(dir, ctx).unwrap();
        let job = eng.trigger("src", Some("[1,2,3]"), None).unwrap();
        eng.step().unwrap(); // src
        eng.step().unwrap(); // split: three children queued at p
        job
    };

    let ctx = Context::new();
    let _ed_regs = regs(&ctx);
    let mut ed = Editor::open(dir, ctx, PortTypes::default()).unwrap();
    ed.apply(C::SetBlockConfig {
        id: "p".into(),
        config: json!({ "tag": "new" }),
    })
    .unwrap();
    drop(ed);

    let ctx = Context::new();
    let _regs = regs(&ctx);
    let eng = Engine::new(dir, ctx).unwrap();
    drain(&eng);
    let merged = read_json(&dir.join(format!("workspaces/m/{job}/out/out/value.json")));
    assert_eq!(merged, json!(["old", "old", "old"]));
}

#[test]
fn v8_qa_02_a_job_missing_its_revision_snapshot_fails_loudly() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    write_split_workflow(dir);
    let ctx = Context::new();
    let _regs = regs(&ctx);
    let eng = Engine::new(dir, ctx).unwrap();
    let job = eng.trigger("src", Some("[1]"), None).unwrap();
    // Pin the job to a revision nobody snapshotted.
    fs::write(dir.join("runs").join(&job).join("revision"), "7").unwrap();
    assert!(eng.step().is_err());
}

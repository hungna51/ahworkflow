//! V7: every edit is snapshotted to `state/revisions/<n>.json`; every job pins
//! the revision it was created at in `runs/<job>/revision` (G2 tests.md, V7-01 to V7-04).

use std::fs;
use std::path::Path;
use std::sync::Arc;

use ahw_core::command::{Command as C, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::model::Position;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::types::PortTypes;
use serde_json::{Map, Value, json};

fn port(n: &str, ty: &str) -> Value {
    json!({ "name": n, "type": ty })
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn pinned(wf: &Path, job: &str) -> String {
    fs::read_to_string(wf.join("runs").join(job).join("revision")).unwrap()
}

fn editor(dir: &Path) -> (Editor, Vec<Registration>) {
    let ctx = Context::new();
    let regs = registry::register_builtins(&ctx).unwrap();
    (Editor::open(dir, ctx, PortTypes::default()).unwrap(), regs)
}

/// Hands its input on unchanged.
fn pass() -> BlockType {
    BlockType {
        kind: "pass".to_owned(),
        inputs: vec![Port::new("in", "json")],
        outputs: vec![Port::new("out", "json")],
        config: Map::new(),
        run: Arc::new(|input| {
            let item = input.inputs.get("in").cloned().unwrap_or(Value::Null);
            Ok(Map::from_iter([("out".to_owned(), item)]))
        }),
    }
}

fn engine(dir: &Path) -> (Engine, Vec<Registration>) {
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register(&ctx, pass()).unwrap());
    (Engine::new(dir, ctx).unwrap(), regs)
}

fn drain(engine: &Engine) {
    while engine.step().unwrap() > 0 {}
}

#[test]
fn v7_01_each_edit_snapshots_the_new_workflow() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    fs::write(
        dir.join("workflow.json"),
        r#"{"schema_version":1,"blocks":[]}"#,
    )
    .unwrap();
    let (mut ed, _regs) = editor(dir);
    let position = Position::default();
    let kind = "manual_input".to_owned();
    ed.apply(C::AddBlock { kind, position }).unwrap();
    let after_1 = read_json(&dir.join("workflow.json"));
    let id = ed.workflow().blocks[0].id.clone();
    ed.apply(C::RenameBlock {
        id,
        title: "Nhập".into(),
    })
    .unwrap();
    ed.undo().unwrap();

    let snap = |n: u64| read_json(&dir.join(format!("state/revisions/{n}.json")));
    assert_eq!(snap(1), after_1);
    assert_eq!(snap(1)["revision"], 1);
    assert_eq!(snap(2)["blocks"][0]["title"], "Nhập");
    assert_eq!(snap(3), read_json(&dir.join("workflow.json")));
    assert_eq!(snap(3)["revision"], 3);
    assert_eq!(snap(3)["blocks"], snap(1)["blocks"]); // undo: back to revision 1's blocks
}

#[test]
fn v7_02_a_new_job_pins_the_current_revision() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let wf = json!({ "schema_version": 1, "revision": 5,
        "blocks": [{ "id": "src", "kind": "manual_input", "outputs": [port("text", "json")] }] });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
    let (eng, _regs) = engine(dir);
    let job = eng.trigger("src", Some("x"), None).unwrap();
    assert_eq!(pinned(dir, &job), "5");
}

#[test]
fn v7_03_split_children_inherit_the_parent_revision() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let wf = json!({ "schema_version": 1, "revision": 1,
        "blocks": [
            { "id": "src", "kind": "manual_input", "outputs": [port("text", "json")] },
            { "id": "s", "kind": "split",
              "inputs": [port("in", "json")], "outputs": [port("item", "json")] },
            { "id": "p", "kind": "pass",
              "inputs": [port("in", "json")], "outputs": [port("out", "json")] },
        ],
        "wires": [{ "from": "src.text", "to": "s.in" }, { "from": "s.item", "to": "p.in" }] });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
    let job = {
        let (eng, _regs) = engine(dir);
        let job = eng.trigger("src", Some("[1,2]"), None).unwrap();
        eng.step().unwrap(); // src runs; the job now waits at the split
        job
    };

    // The workflow changes before the split runs.
    let (mut ed, _ed_regs) = editor(dir);
    ed.apply(C::MoveBlock {
        id: "p".into(),
        position: Position { x: 10.0, y: 10.0 },
    })
    .unwrap();
    assert_eq!(ed.workflow().revision, 2);
    drop(ed);

    let (eng, _regs) = engine(dir);
    drain(&eng);
    assert_eq!(pinned(dir, &job), "1");
    for n in 1..=2 {
        let child = format!("{job}.{n}");
        assert!(dir.join(format!("workspaces/p/{child}/done.json")).exists());
        assert_eq!(pinned(dir, &child), "1");
    }
    // A job created now gets the new revision.
    let fresh = eng.trigger("src", Some("[3]"), None).unwrap();
    assert_eq!(pinned(dir, &fresh), "2");
}

#[test]
fn v7_04_a_never_edited_workflow_runs_at_revision_0() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let wf = json!({ "schema_version": 1,
        "blocks": [{ "id": "src", "kind": "manual_input", "outputs": [port("text", "json")] }] });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
    let (eng, _regs) = engine(dir);
    let job = eng.trigger("src", Some("x"), None).unwrap();
    drain(&eng);
    assert!(!dir.join("state/revisions").exists());
    assert!(dir.join(format!("workspaces/src/{job}/done.json")).exists());
    assert_eq!(pinned(dir, &job), "0");
}

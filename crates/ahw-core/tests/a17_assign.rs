//! A-17 (docs/specs/G4-phong-ai-model/tests.md): `assign_all` sets `model` on every
//! `ai` block of a workflow in one undo step; `assign_model` sets one block; blocks of other
//! kinds are never touched.

use std::fs;
use std::path::Path;

use ahw_core::command::Editor;
use ahw_core::context::Context;
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

fn block(id: &str, kind: &str, config: Value) -> Value {
    json!({ "id": id, "kind": kind, "config": config })
}

fn make(dir: &Path) {
    let blocks = json!([
        block(
            "ai-1",
            "ai",
            json!({ "model": "old", "prompt": "p1", "max_steps": 5 })
        ),
        block("ai-2", "ai", json!({ "model": null, "prompt": "p2" })),
        block(
            "p-1",
            "process",
            json!({ "command": ["x"], "model": "keep" })
        ),
        block("ai-3", "ai", json!({ "model": "old", "prompt": "p3" })),
    ]);
    let wf = json!({ "schema_version": 1, "name": "t", "blocks": blocks, "wires": [] });
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
}

fn editor(dir: &Path) -> Editor {
    Editor::open(dir, Context::new(), PortTypes::default()).unwrap()
}

fn models(ed: &Editor) -> Vec<(String, Value)> {
    ed.workflow()
        .blocks
        .iter()
        .map(|b| {
            (
                b.id.clone(),
                b.config.get("model").cloned().unwrap_or(Value::Null),
            )
        })
        .collect()
}

#[test]
fn a17_01_assign_all_changes_every_ai_block_and_only_those() {
    let tmp = tempfile::tempdir().unwrap();
    make(tmp.path());
    let mut ed = editor(tmp.path());
    assert_eq!(ed.assign_all("new").unwrap(), 3);
    assert_eq!(
        models(&ed),
        [
            ("ai-1", json!("new")),
            ("ai-2", json!("new")),
            ("p-1", json!("keep")),
            ("ai-3", json!("new"))
        ]
        .map(|(i, v)| (i.to_owned(), v))
    );
    // The rest of each config stays.
    let first = &ed.workflow().blocks[0].config;
    assert_eq!(first["prompt"], "p1");
    assert_eq!(first["max_steps"], 5);
    // The file on disk says the same.
    assert_eq!(models(&editor(tmp.path())), models(&ed));
}

#[test]
fn a17_02_one_undo_gives_everything_back_and_redo_does_it_again() {
    let tmp = tempfile::tempdir().unwrap();
    make(tmp.path());
    let mut ed = editor(tmp.path());
    let before = models(&ed);
    ed.assign_all("new").unwrap();
    assert!(ed.undo().unwrap());
    assert_eq!(models(&ed), before);
    assert!(!ed.undo().unwrap(), "the whole assign was one step");
    assert!(ed.redo().unwrap());
    assert_eq!(models(&ed)[0].1, json!("new"));
    assert_eq!(models(&editor(tmp.path())), models(&ed));
}

#[test]
fn a17_03_assign_model_changes_one_block_and_undoes() {
    let tmp = tempfile::tempdir().unwrap();
    make(tmp.path());
    let mut ed = editor(tmp.path());
    let before = models(&ed);
    ed.assign_model("ai-2", "solo").unwrap();
    let after = models(&ed);
    assert_eq!(after[1].1, json!("solo"));
    assert_eq!(after[0], before[0]);
    assert_eq!(after[3], before[3]);
    assert!(ed.undo().unwrap());
    assert_eq!(models(&ed), before);
}

#[test]
fn a17_04_a_block_that_is_not_ai_or_does_not_exist_is_refused_and_nothing_changes() {
    let tmp = tempfile::tempdir().unwrap();
    make(tmp.path());
    let mut ed = editor(tmp.path());
    let before = models(&ed);
    let err = ed.assign_model("p-1", "x").unwrap_err().to_string();
    assert!(err.contains("p-1") && err.contains("ai"), "{err}");
    assert!(
        ed.assign_model("ghost", "x")
            .unwrap_err()
            .to_string()
            .contains("ghost")
    );
    assert!(
        ed.assign_model("ai-1", "").is_err(),
        "an empty model id is not a model"
    );
    assert_eq!(models(&ed), before);
    assert!(!ed.undo().unwrap(), "a refused command leaves no undo step");
}

#[test]
fn a17_05_a_workflow_without_ai_blocks_changes_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let wf =
        json!({ "schema_version": 1, "blocks": [block("p-1", "process", json!({}))], "wires": [] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let mut ed = editor(tmp.path());
    let revision = ed.workflow().revision;
    assert_eq!(ed.assign_all("m").unwrap(), 0);
    assert_eq!(ed.workflow().revision, revision);
    assert!(!ed.undo().unwrap());
}

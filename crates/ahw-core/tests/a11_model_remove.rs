//! A-11: removing a model that blocks use reports those blocks; afterwards
//! each of them reports "chưa chọn model" when it runs, and nothing else changes.

use std::fs;
use std::path::{Path, PathBuf};

use ahw_core::ai::models::{ModelDef, ModelKind, Models, ModelsError};
use ahw_core::command::{add_model, remove_model};
use ahw_core::context::Context;
use serde_json::json;

fn def(id: &str) -> ModelDef {
    ModelDef {
        id: id.to_owned(),
        name: id.to_owned(),
        kind: ModelKind::Anthropic,
        model_id: "claude-x".to_owned(),
        endpoint: String::new(),
        key_env: "AHW_TEST_KEY".to_owned(),
        price_in: 1.0,
        price_out: 5.0,
        context_tokens: 200_000,
        max_parallel: 4,
    }
}

fn workflow(root: &Path, name: &str, blocks: serde_json::Value) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    let wf = json!({ "schema_version": 1, "blocks": blocks, "wires": [] });
    fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
    dir
}

fn ai(id: &str, model: serde_json::Value) -> serde_json::Value {
    json!({ "id": id, "kind": "ai", "config": { "model": model } })
}

struct Setup {
    _tmp: tempfile::TempDir,
    models: Models,
    wf_a: PathBuf,
    wf_b: PathBuf,
}

fn setup() -> Setup {
    let tmp = tempfile::tempdir().unwrap();
    let models = Models::open(tmp.path().join("models.json"));
    add_model(&models, def("m1")).unwrap();
    add_model(&models, def("m2")).unwrap();
    let wf_a = workflow(
        tmp.path(),
        "wf-a",
        json!([
            ai("a1", json!("m1")),
            ai("a2", json!("m2")),
            // Not an `ai` block: its `model` key means nothing here.
            { "id": "p1", "kind": "process", "config": { "model": "m1" } }
        ]),
    );
    let wf_b = workflow(tmp.path(), "wf-b", json!([ai("b1", json!("m1"))]));
    Setup {
        _tmp: tmp,
        models,
        wf_a,
        wf_b,
    }
}

#[test]
fn a11_01_removing_a_used_model_lists_the_blocks_it_affects() {
    let s = setup();
    let removed = remove_model(&s.models, "m1", &[&s.wf_a, &s.wf_b]).unwrap();
    let hit: Vec<(&str, &str)> = removed
        .affected
        .iter()
        .map(|a| (a.workflow.as_str(), a.block.as_str()))
        .collect();
    assert_eq!(hit, [("wf-a", "a1"), ("wf-b", "b1")]);
}

#[test]
fn a11_02_an_unused_model_affects_nothing() {
    let s = setup();
    add_model(&s.models, def("m3")).unwrap();
    let removed = remove_model(&s.models, "m3", &[&s.wf_a, &s.wf_b]).unwrap();
    assert!(removed.affected.is_empty());
}

#[test]
fn a11_03_after_removal_the_block_says_no_model_chosen_and_others_run_on() {
    let s = setup();
    remove_model(&s.models, "m1", &[&s.wf_a, &s.wf_b]).unwrap();

    let err = s.models.resolve("a1", Some("m1")).unwrap_err();
    assert!(matches!(err, ModelsError::NoModel { .. }));
    let text = err.to_string();
    assert!(text.contains("chưa chọn model"), "{text}");
    assert!(text.contains("a1"), "names the block: {text}");

    // A block with no model at all says the same.
    assert!(
        s.models
            .resolve("a1", None)
            .unwrap_err()
            .to_string()
            .contains("chưa chọn model")
    );
    // A block on another model is not affected.
    assert_eq!(s.models.resolve("a2", Some("m2")).unwrap(), def("m2"));
}

#[test]
fn a11_04_workflows_are_not_rewritten_to_another_model() {
    let s = setup();
    let before = (
        fs::read(s.wf_a.join("workflow.json")).unwrap(),
        fs::read(s.wf_b.join("workflow.json")).unwrap(),
    );
    remove_model(&s.models, "m1", &[&s.wf_a, &s.wf_b]).unwrap();
    assert_eq!(fs::read(s.wf_a.join("workflow.json")).unwrap(), before.0);
    assert_eq!(fs::read(s.wf_b.join("workflow.json")).unwrap(), before.1);
}

#[test]
fn a11_05_the_list_is_a_service_the_blocks_read_at_run_time() {
    let s = setup();
    let ctx = Context::new();
    let _reg = ahw_core::ai::models::provide(&ctx, s.models.path());
    let svc = ctx
        .service::<Models>("ai.models")
        .expect("service is provided");
    assert_eq!(svc.resolve("a2", Some("m2")).unwrap(), def("m2"));
    // The file is read each time: a removal after providing is seen at once.
    remove_model(&s.models, "m2", &[]).unwrap();
    assert!(svc.resolve("a2", Some("m2")).is_err());
}

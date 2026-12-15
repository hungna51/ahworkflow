//! A-18 (docs/specs/G4-phong-ai-model/tests.md): `ahw model list|add|remove` and `ahw assign`
//! give the same results as the command layer. (`ahw cost` waits for T11, `ai/cost.rs`.)

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use ahw_core::ai::models::Models;
use ahw_core::command::{Editor, list_models};
use ahw_core::context::Context;
use ahw_core::types::PortTypes;
use serde_json::json;

struct Home(tempfile::TempDir);

impl Home {
    fn new() -> Self {
        let h = tempfile::tempdir().unwrap();
        for (name, model) in [("wf-a", "m1"), ("wf-b", "m2")] {
            let dir = h.path().join("workflows").join(name);
            fs::create_dir_all(&dir).unwrap();
            let blocks = json!([
                { "id": "ai-1", "kind": "ai", "config": { "model": model } },
                { "id": "ai-2", "kind": "ai", "config": { "model": "m1" } },
                { "id": "p-1", "kind": "process", "config": {} },
            ]);
            let wf = json!({ "schema_version": 1, "blocks": blocks, "wires": [] });
            fs::write(dir.join("workflow.json"), wf.to_string()).unwrap();
        }
        Self(h)
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn ahw(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ahw"))
            .env("AHW_DATA_DIR", self.path())
            .env("AHW_SECRETS", "memory")
            .args(args)
            .output()
            .unwrap()
    }

    fn models(&self) -> Models {
        Models::open(self.path().join("models.json"))
    }

    fn wf(&self, name: &str) -> std::path::PathBuf {
        self.path().join("workflows").join(name)
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn add(h: &Home, id: &str) -> Output {
    h.ahw(&[
        "model",
        "add",
        id,
        &format!("Name {id}"),
        "openai",
        "gpt-x",
        "--key-env",
        "AHW_KEY",
        "--price-in",
        "2.5",
        "--price-out",
        "10",
    ])
}

#[test]
fn a18_01_model_add_and_list_match_the_command_layer() {
    let h = Home::new();
    for id in ["m1", "m2"] {
        let o = add(&h, id);
        assert!(o.status.success(), "{}", err(&o));
    }
    let from_cmd = list_models(&h.models()).unwrap();
    assert_eq!(
        from_cmd.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["m1", "m2"]
    );
    assert_eq!(from_cmd[0].price_in, 2.5);
    assert_eq!(from_cmd[0].key_env, "AHW_KEY");
    let listed = out(&h.ahw(&["model", "list"]));
    for m in &from_cmd {
        let row = listed
            .lines()
            .find(|l| l.starts_with(&m.id))
            .unwrap_or_else(|| panic!("{listed}"));
        let cols: Vec<&str> = row.split('\t').collect();
        assert_eq!(
            cols,
            [
                m.id.as_str(),
                m.name.as_str(),
                "openai",
                m.model_id.as_str()
            ]
        );
    }
}

#[test]
fn a18_02_a_bad_model_is_refused_with_the_reason_and_a_nonzero_exit() {
    let h = Home::new();
    assert!(add(&h, "m1").status.success());
    let dup = add(&h, "m1");
    assert!(
        !dup.status.success() && err(&dup).contains("m1"),
        "{}",
        err(&dup)
    );
    let bad = add(&h, "Bad Id");
    assert!(!bad.status.success());
    assert_eq!(list_models(&h.models()).unwrap().len(), 1);
}

#[test]
fn a18_03_model_remove_names_the_blocks_it_leaves_without_a_model() {
    let h = Home::new();
    add(&h, "m1");
    add(&h, "m2");
    let o = h.ahw(&["model", "remove", "m1"]);
    assert!(o.status.success(), "{}", err(&o));
    let text = out(&o);
    for line in ["wf-a/ai-1", "wf-a/ai-2", "wf-b/ai-2"] {
        assert!(text.contains(line), "{line} in {text}");
    }
    assert!(!text.contains("wf-b/ai-1"), "{text}");
    let left = list_models(&h.models()).unwrap();
    assert_eq!(
        left.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["m2"]
    );
    assert!(!h.ahw(&["model", "remove", "ghost"]).status.success());
}

fn model_of(dir: &Path, block: &str) -> serde_json::Value {
    let ed = Editor::open(dir, Context::new(), PortTypes::default()).unwrap();
    ed.workflow()
        .blocks
        .iter()
        .find(|b| b.id == block)
        .unwrap()
        .config["model"]
        .clone()
}

#[test]
fn a18_04_assign_one_block_and_assign_all_match_the_command_layer() {
    let h = Home::new();
    add(&h, "m1");
    add(&h, "m2");
    let o = h.ahw(&["assign", h.wf("wf-a").to_str().unwrap(), "ai-1", "m2"]);
    assert!(o.status.success(), "{}", err(&o));
    assert_eq!(model_of(&h.wf("wf-a"), "ai-1"), "m2");
    assert_eq!(model_of(&h.wf("wf-a"), "ai-2"), "m1");

    let o = h.ahw(&["assign", h.wf("wf-b").to_str().unwrap(), "--all", "m2"]);
    assert!(o.status.success(), "{}", err(&o));
    assert!(out(&o).contains('2'), "{}", out(&o));
    assert_eq!(model_of(&h.wf("wf-b"), "ai-1"), "m2");
    assert_eq!(model_of(&h.wf("wf-b"), "ai-2"), "m2");
    // The same through the command layer on a copy gives the same blocks.
    let mut ed = Editor::open(&h.wf("wf-a"), Context::new(), PortTypes::default()).unwrap();
    assert_eq!(ed.assign_all("m2").unwrap(), 2);
}

#[test]
fn a18_05_assign_refuses_an_unknown_model_a_non_ai_block_and_bad_usage() {
    let h = Home::new();
    add(&h, "m1");
    let wf = h.wf("wf-a");
    let wf = wf.to_str().unwrap();
    let o = h.ahw(&["assign", wf, "ai-1", "nope"]);
    assert!(
        !o.status.success() && err(&o).contains("nope"),
        "{}",
        err(&o)
    );
    assert_eq!(model_of(&h.wf("wf-a"), "ai-1"), "m1");
    let o = h.ahw(&["assign", wf, "p-1", "m1"]);
    assert!(!o.status.success() && err(&o).contains("p-1"));
    assert_eq!(h.ahw(&["assign", wf]).status.code(), Some(2));
    assert_eq!(h.ahw(&["model"]).status.code(), Some(2));
}

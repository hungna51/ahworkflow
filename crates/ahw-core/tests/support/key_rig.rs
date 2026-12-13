//! A workflow `a` (manual_input) -> `b` (ai) whose model's key is only in a `MemStore`
//! registered as the `secrets` service (E-09, E-10). Include with
//! `#[path = "support/key_rig.rs"] mod key_rig;`.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::ai::{limits, models, skill};
use ahw_core::command::add_model;
use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::registry;
use ahw_core::secrets::{self, MemStore, SecretStore, key_name};
use serde_json::json;

/// No variable of this name is ever set: the key must come from the store.
pub const VAR: &str = "AHW_E09_NEVER_SET";

pub struct KeyRig {
    pub dir: tempfile::TempDir,
    pub engine: Engine,
    _regs: Vec<Registration>,
}

pub fn model(kind: ModelKind, endpoint: &str) -> ModelDef {
    ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind,
        model_id: "x".into(),
        endpoint: endpoint.into(),
        key_env: VAR.into(),
        price_in: 0.0,
        price_out: 0.0,
        context_tokens: 128_000,
        max_parallel: 4,
    }
}

/// The rig with `key` saved for `m1` in the store; the workflow is under `dir/wf`, the
/// data folder (`models.json`, `settings.json`, `actions.jsonl`) under `dir/data`.
pub fn key_rig(model: ModelDef, key: &str) -> KeyRig {
    assert!(std::env::var_os(VAR).is_none());
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();

    let store = MemStore::default();
    store.set(&key_name(&model.id), key).unwrap();
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_ai(&ctx).unwrap());
    regs.push(limits::provide(&ctx));
    regs.push(skill::provide(&ctx, &data.join("skills")));
    regs.push(models::provide(&ctx, &data.join("models.json")));
    regs.push(secrets::provide(&ctx, Arc::new(store)));
    add_model(&Models::open(data.join("models.json")), model).unwrap();

    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "b", "kind": "ai", "config": { "model": "m1", "prompt": "hỏi: {{in.in}}" },
          "inputs": [{ "name": "in", "type": "text" }],
          "outputs": [{ "name": "out", "type": "json" }] }
    ], "wires": [{ "from": "a.text", "to": "b.in" }] });
    let wf_dir = dir.path().join("wf");
    fs::create_dir_all(&wf_dir).unwrap();
    fs::write(wf_dir.join("workflow.json"), wf.to_string()).unwrap();
    let engine = Engine::new(&wf_dir, ctx).unwrap();
    KeyRig {
        dir,
        engine,
        _regs: regs,
    }
}

impl KeyRig {
    pub fn wf(&self) -> PathBuf {
        self.dir.path().join("wf")
    }

    /// Runs `a` then `b` once; the result of `b`'s step, as text.
    pub fn run(&self) -> Result<String, String> {
        let job = self.engine.trigger("a", Some("x"), None).unwrap();
        self.engine.step().unwrap();
        self.engine.step().map(|_| job).map_err(|e| e.to_string())
    }
}

/// Every file under `dir` whose bytes contain `needle`.
pub fn files_containing(dir: &Path, needle: &str) -> Vec<String> {
    let mut hits = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            hits.extend(files_containing(&path, needle));
        } else if String::from_utf8_lossy(&fs::read(&path).unwrap()).contains(needle) {
            hits.push(path.display().to_string());
        }
    }
    hits
}

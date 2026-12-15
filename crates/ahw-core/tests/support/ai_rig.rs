//! A workflow `a` (manual_input) -> `b` (ai) on a fake model, for the tests of the agent loop
//! (A-06, A-13, A-14). Include with `#[path = "support/ai_rig.rs"] mod ai_rig;`.

#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;

use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::ai::{limits, models, skill};
use ahw_core::command::add_model;
use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::events::{self, Event, EventKind};
use ahw_core::{plugin, registry};
use serde_json::{Value, json};

pub const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

pub struct Rig {
    pub dir: tempfile::TempDir,
    pub engine: Engine,
    _regs: Vec<Registration>,
}

/// The model `m1` of kind `openai` at `endpoint`; no key is needed.
pub fn model(endpoint: &str, context_tokens: u64) -> ModelDef {
    ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind: ModelKind::OpenAi,
        model_id: "gpt-test".into(),
        endpoint: endpoint.into(),
        key_env: String::new(),
        price_in: 2.0,
        price_out: 8.0,
        context_tokens,
        max_parallel: 4,
    }
}

/// Tools `peek` (read, echoes its arguments) and `hang` (read, never returns and starts a
/// helper process) from `plugin.toml`.
fn tools_toml() -> String {
    let exe = PLUGIN.replace('\\', "/");
    format!(
        r#"
[[tool]]
name = "peek"
description = "echoes"
level = "read"
command = ["{exe}", "echo"]

[[tool]]
name = "hang"
description = "never returns"
level = "read"
command = ["{exe}", "tree"]
"#
    )
}

/// `block` is the config of `b` (`model` and `prompt` are filled in when absent).
pub fn rig(model: ModelDef, block: Value) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    fs::create_dir_all(data.join("plugin")).unwrap();
    fs::write(data.join("plugin/plugin.toml"), tools_toml()).unwrap();

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_ai(&ctx).unwrap());
    regs.push(limits::provide(&ctx));
    regs.push(skill::provide(&ctx, &data.join("skills")));
    regs.push(models::provide(&ctx, &data.join("models.json")));
    add_model(&Models::open(data.join("models.json")), model).unwrap();
    regs.extend(plugin::load(&ctx, &data.join("plugin")).unwrap());

    let mut config = json!({ "model": "m1", "prompt": "hỏi: {{in.in}}" });
    config
        .as_object_mut()
        .unwrap()
        .extend(block.as_object().unwrap().clone());
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "b", "kind": "ai", "config": config,
          "inputs": [{ "name": "in", "type": "text" }],
          "outputs": [{ "name": "out", "type": "json" }] }
    ], "wires": [{ "from": "a.text", "to": "b.in" }] });
    let wf_dir = dir.path().join("wf");
    fs::create_dir_all(&wf_dir).unwrap();
    fs::write(wf_dir.join("workflow.json"), wf.to_string()).unwrap();
    let engine = Engine::new(&wf_dir, ctx).unwrap();
    Rig {
        dir,
        engine,
        _regs: regs,
    }
}

impl Rig {
    /// Writes `skills/<name>/SKILL.md`.
    pub fn skill(&self, name: &str, text: &str) {
        let dir = self.dir.path().join("data/skills").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("SKILL.md"), text).unwrap();
    }

    pub fn wf(&self) -> PathBuf {
        self.dir.path().join("wf")
    }

    /// Queues one job with the text `x` at `a`, runs `a`, so the next `step` runs `b`.
    pub fn start(&self) -> String {
        let job = self.engine.trigger("a", Some("x"), None).unwrap();
        self.engine.step().unwrap();
        job
    }

    pub fn events(&self, job: &str) -> Vec<Event> {
        events::read(&self.wf(), job).unwrap()
    }

    /// The `kind` tags of the events of `job`, in order.
    pub fn kinds(&self, job: &str) -> Vec<String> {
        let tag = |k: &EventKind| {
            serde_json::to_value(k).unwrap()["kind"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        self.events(job).iter().map(|e| tag(&e.kind)).collect()
    }

    pub fn out(&self, job: &str) -> Value {
        let path = self
            .wf()
            .join("workspaces/b")
            .join(job)
            .join("out/out/value.json");
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }
}

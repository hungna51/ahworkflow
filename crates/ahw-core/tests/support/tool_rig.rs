//! A data folder for the assistant's tools (AS-06 to AS-10): workflows `wf` (blocks `a`, `b`,
//! no `ai`) and `smart` (`a` -> `b`, an `ai` block), the model `m1` whose key is in a
//! `MemStore`, and a `Host` that runs the real engine hosts and records `open_workflow`.
//! Include with `#[path = "support/tool_rig.rs"] mod tool_rig;`.

#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::ai::{limits, models, skill};
use ahw_core::assistant::app::{AppEnv, UiAsk};
use ahw_core::assistant::tools::{Host, Tools};
use ahw_core::command::add_model;
use ahw_core::context::{Context, Registration};
use ahw_core::host;
use ahw_core::registry;
use ahw_core::secrets::{self, MemStore, SecretStore, key_name};
use serde_json::json;

pub const KEY: &str = "sk-tool-rig-secret-777";

/// A `Remover` that records the paths instead of using the Recycle Bin.
#[derive(Default)]
pub struct RecRemover(pub Mutex<Vec<PathBuf>>);

impl ahw_core::retention::Remover for RecRemover {
    fn remove(&self, path: &std::path::Path) -> std::io::Result<()> {
        self.0.lock().unwrap().push(path.to_owned());
        // The temp folder only; the real Recycle Bin is never touched.
        std::fs::remove_dir_all(path)
    }
}

pub struct FakeHost {
    ctx: Context,
    root: PathBuf,
    hosts: Mutex<HashMap<String, Arc<host::Host>>>,
    pub opened: Mutex<Vec<String>>,
    /// What the window was asked, and whether it says the user is changing things.
    pub asks: Mutex<Vec<UiAsk>>,
    pub editing: Mutex<bool>,
}

impl Host for FakeHost {
    fn engine(&self, workflow: &str) -> Result<Arc<host::Host>, String> {
        let mut hosts = self.hosts.lock().unwrap();
        Ok(Arc::clone(hosts.entry(workflow.to_owned()).or_insert_with(
            || Arc::new(host::Host::new(&self.root.join(workflow), self.ctx.clone())),
        )))
    }
    fn open_workflow(&self, workflow: &str) -> Result<(), String> {
        self.opened.lock().unwrap().push(workflow.to_owned());
        Ok(())
    }
    fn ui(&self, ask: UiAsk) -> Result<serde_json::Value, String> {
        let answer = match &ask {
            UiAsk::Editing(_) => json!(*self.editing.lock().unwrap()),
            UiAsk::Png(_) => json!([137, 80, 78, 71]),
            UiAsk::Try(rules) => json!({ "seen": 3, "codes": [], "rules": rules.len() }),
            _ => json!(null),
        };
        self.asks.lock().unwrap().push(ask);
        Ok(answer)
    }
}

impl FakeHost {
    pub fn engine_of(&self, workflow: &str) -> Arc<host::Host> {
        self.engine(workflow).unwrap()
    }
}

pub struct ToolRig {
    pub dir: tempfile::TempDir,
    pub ctx: Context,
    pub host: Arc<FakeHost>,
    pub tools: Arc<Tools>,
    pub store: Arc<MemStore>,
    pub removed: Arc<RecRemover>,
    pub settings: Arc<ahw_core::settings::SettingsStore>,
    _regs: Vec<Registration>,
}

fn workflow(ai: bool) -> String {
    let second = if ai {
        json!({ "id": "b", "kind": "ai", "config": { "model": "m1", "prompt": "x" },
                "inputs": [{ "name": "in", "type": "text" }],
                "outputs": [{ "name": "out", "type": "json" }] })
    } else {
        json!({ "id": "b", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] })
    };
    let wires = if ai {
        json!([{ "from": "a.text", "to": "b.in" }])
    } else {
        json!([])
    };
    json!({ "schema_version": 1, "name": if ai { "Smart" } else { "Plain" }, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
        second ], "wires": wires })
    .to_string()
}

pub fn rig() -> ToolRig {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    for (name, ai) in [("wf", false), ("smart", true)] {
        let d = data.join("workflows").join(name);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("workflow.json"), workflow(ai)).unwrap();
    }
    fs::write(data.join("workflows/wf/note.log"), "line one\nline two\n").unwrap();

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_ai(&ctx).unwrap());
    regs.push(limits::provide(&ctx));
    regs.push(skill::provide(&ctx, &data.join("skills")));
    regs.push(models::provide(&ctx, &data.join("models.json")));
    add_model(
        &Models::open(data.join("models.json")),
        ModelDef {
            id: "m1".into(),
            name: "M1".into(),
            kind: ModelKind::OpenAi,
            model_id: "x".into(),
            endpoint: String::new(),
            key_env: "AHW_TOOL_RIG_NEVER_SET".into(),
            price_in: 1.0,
            price_out: 2.0,
            context_tokens: 1000,
            max_parallel: 1,
        },
    )
    .unwrap();
    let store = Arc::new(MemStore::default());
    store.set(&key_name("m1"), KEY).unwrap();
    let dyn_store: Arc<dyn SecretStore> = store.clone();
    regs.push(secrets::provide(&ctx, dyn_store));
    regs.push(ahw_core::actions::provide(
        &ctx,
        ahw_core::actions::ActionLog::open(data),
    ));

    let host = Arc::new(FakeHost {
        ctx: ctx.clone(),
        root: data.join("workflows"),
        hosts: Mutex::default(),
        opened: Mutex::default(),
        asks: Mutex::default(),
        editing: Mutex::default(),
    });
    let removed = Arc::new(RecRemover::default());
    let tools = Tools::new(ctx.clone(), data, host.clone())
        .with_remover(removed.clone())
        .with_env(|_| None)
        .with_plugins(Arc::new(ahw_core::plugins::PluginManager::new(
            Context::new(),
            data,
        )));
    let (settings, _) = ahw_core::settings::SettingsStore::open(data.join("settings.json"));
    ToolRig {
        settings: Arc::new(settings),
        dir,
        ctx,
        host,
        tools: Arc::new(tools),
        store,
        removed,
        _regs: regs,
    }
}

impl ToolRig {
    /// The tools as the assistant panel has them; skills are in `skills` of the folder.
    pub fn app_tools(&self) -> Tools {
        Tools::clone(&self.tools).with_app(AppEnv {
            skills_dir: self.dir.path().join("claude-skills"),
            downloads: self.dir.path().to_owned(),
            settings: self.settings.clone(),
        })
    }

    /// A finished job of `wf` whose last event is from the year 1970.
    pub fn old_job(&self, job: &str) {
        use ahw_core::events::{self, Event, EventKind};
        let wf = self.dir.path().join("workflows/wf");
        let ev = Event {
            time_ms: 1,
            job: job.into(),
            block: "a".into(),
            kind: EventKind::Finished,
        };
        events::append(&wf, &ev).unwrap();
    }
}

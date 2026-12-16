//! Shared by the `run_workflow` tests (G11 B1): a data folder holding several workflows that
//! share one `Context`, so a call in one reaches the others as the app does.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::registry::{self, BlockType, Port};
use serde_json::{Map, Value, json};

pub struct Rig {
    pub tmp: tempfile::TempDir,
    pub ctx: Context,
    _regs: Vec<Registration>,
}

/// Outputs its `value` config on `out`: a way to put any JSON into a wire.
fn emit() -> BlockType {
    BlockType {
        kind: "emit".to_owned(),
        inputs: vec![Port::new("in", "json")],
        outputs: vec![Port::new("out", "json")],
        config: Map::from_iter([("value".to_owned(), json!(0))]),
        run: Arc::new(|input| {
            let v = input.config.get("value").cloned().unwrap_or(Value::Null);
            Ok(Map::from_iter([("out".to_owned(), v)]))
        }),
    }
}

pub fn port(name: &str, ty: &str) -> Value {
    json!({ "name": name, "type": ty })
}

/// A `manual_input` with the two ports `ahw trigger` feeds.
pub fn input(id: &str, config: Value) -> Value {
    json!({ "id": id, "kind": "manual_input", "config": config,
        "outputs": [port("text", "json"), port("file", "file")] })
}

/// A `run_workflow` block calling block `block` of `workflow`.
pub fn call(id: &str, workflow: &str, block: &str, data: &str, files: &str) -> Value {
    json!({ "id": id, "kind": "run_workflow",
        "inputs": [port("data", "json"), port("files", "file")],
        "outputs": [port("out", "json")],
        "config": { "workflow": workflow, "block": block, "data_port": data, "files_port": files } })
}

pub fn wire(from: &str, to: &str) -> Value {
    json!({ "from": from, "to": to })
}

impl Rig {
    pub fn new() -> Self {
        let ctx = Context::new();
        let mut regs = registry::register_builtins(&ctx).unwrap();
        regs.push(registry::register_approval(&ctx).unwrap());
        regs.push(registry::register_run_workflow(&ctx).unwrap());
        regs.push(registry::register(&ctx, emit()).unwrap());
        Self {
            tmp: tempfile::tempdir().unwrap(),
            ctx,
            _regs: regs,
        }
    }

    pub fn dir(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    /// Writes workflow `name` and returns its folder.
    pub fn write(&self, name: &str, blocks: Value, wires: Value) -> PathBuf {
        let dir = self.dir(name);
        fs::create_dir_all(&dir).unwrap();
        let flow = json!({ "schema_version": 1, "blocks": blocks, "wires": wires });
        fs::write(dir.join("workflow.json"), flow.to_string()).unwrap();
        dir
    }

    pub fn engine(&self, name: &str) -> Engine {
        Engine::new(&self.dir(name), self.ctx.clone()).unwrap()
    }

    /// The usual caller `wfa`: `src` feeds `call`, which calls `block` of `wfb` through the
    /// ports `data` and `files`.
    pub fn caller(&self, block: &str, data: &str, files: &str) -> Engine {
        self.caller_named("wfa", block, data, files)
    }

    pub fn caller_named(&self, name: &str, block: &str, data: &str, files: &str) -> Engine {
        self.write(
            name,
            json!([
                input("src", json!({ "files_per_job": "all" })),
                call("call", "wfb", block, data, files)
            ]),
            json!([
                wire("src.text", "call.data"),
                wire("src.file", "call.files")
            ]),
        );
        self.engine(name)
    }
}

/// Runs every block of `e` until nothing is left to run.
pub fn drain(e: &Engine) {
    while e.step().unwrap() > 0 {}
}

/// Like [`drain`], but the text of the first error instead of a panic.
pub fn drain_err(e: &Engine) -> Option<String> {
    loop {
        match e.step() {
            Ok(0) => return None,
            Ok(_) => {}
            Err(err) => return Some(err.to_string()),
        }
    }
}

pub fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// What `call` of workflow `dir` answered for `job` on its `out` port.
pub fn answer(dir: &Path, job: &str) -> Value {
    read_json(
        &dir.join("workspaces/call")
            .join(job)
            .join("out/out/value.json"),
    )
}

/// The jobs waiting in the queue of `block` of workflow `dir`.
pub fn queued(dir: &Path, block: &str) -> Vec<String> {
    ahw_core::store::Queue::open(dir, block)
        .unwrap()
        .jobs()
        .unwrap()
}

/// The folder a job of `block` works in.
pub fn ws(dir: &Path, block: &str, job: &str) -> PathBuf {
    dir.join("workspaces").join(block).join(job)
}

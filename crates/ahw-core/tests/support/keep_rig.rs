//! A workflow `a` (manual_input) -> one or more `ai` blocks on a fake model, for the G12
//! tests of kept conversations (tests.md "Quy ước chung"). Include with
//! `#[path = "support/keep_rig.rs"] mod keep_rig;` after `fake_model`.
//!
//! Every `ai` block has one text input port `ma`, so `{{in.ma}}` is the text the job was
//! triggered with. The clock is a `FakeClock`; the key store is in memory.

#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use ahw_core::ai::keep::{self, Clock, FakeClock};
use ahw_core::ai::models::{ModelDef, ModelKind, Models};
use ahw_core::ai::{limits, models, skill};
use ahw_core::command::add_model;
use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::events::{self, Event, EventKind};
use ahw_core::secrets::{self, MemStore, SecretStore};
use ahw_core::{plugin, registry};
use serde_json::{Map, Value, json};

use crate::fake_model::FakeModel;

pub const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
/// The fake clock starts here (milliseconds).
pub const T0: u64 = 1_800_000_000_000;
pub const HOUR: u64 = 3_600_000;
pub const MIN: u64 = 60_000;
pub const API_KEY: &str = "sk-kh-API";

pub struct Kr {
    pub dir: tempfile::TempDir,
    pub engine: Engine,
    pub clock: Arc<FakeClock>,
    pub fake: FakeModel,
    pub store: Arc<MemStore>,
    pub ctx: Context,
    pub kind: ModelKind,
    _regs: Vec<Registration>,
}

/// Tools `read` (echoes its arguments as the result) and `hang` (never returns).
fn tools_toml() -> String {
    let exe = PLUGIN.replace('\\', "/");
    format!(
        r#"
[[tool]]
name = "read"
description = "echoes"
level = "read"
command = ["{exe}", "echo"]

[[tool]]
name = "read_file"
description = "the text of a file"
level = "read"
command = ["{exe}", "tool", "read-file"]

[[tool]]
name = "big"
description = "a result of `bytes` characters"
level = "read"
command = ["{exe}", "tool", "big"]

[[tool]]
name = "write"
description = "echoes"
level = "undoable"
command = ["{exe}", "echo"]

[[setting]]
key = "bi_mat"
label = "Bí mật"
kind = "secret"
"#
    )
}

/// The default config of every `ai` block; a `null` in `over` removes the key.
pub fn base_config(over: &Value) -> Value {
    let mut cfg = json!({
        "model": "m1", "prompt": "hỏi: {{in.ma}}", "tools": ["read"],
        "keep": true, "keep_key": "{{in.ma}}"
    });
    let map = cfg.as_object_mut().unwrap();
    for (k, v) in over.as_object().cloned().unwrap_or_default() {
        if v.is_null() {
            map.remove(&k);
        } else {
            map.insert(k, v);
        }
    }
    cfg
}

pub fn model_def(kind: ModelKind, endpoint: &str, context_tokens: u64) -> ModelDef {
    let endpoint = match kind {
        ModelKind::Anthropic => endpoint.to_owned(),
        _ => format!("{endpoint}/v1"),
    };
    ModelDef {
        id: "m1".into(),
        name: "M1".into(),
        kind,
        model_id: "model-test".into(),
        endpoint,
        key_env: String::new(),
        price_in: 3.0,
        price_out: 15.0,
        context_tokens,
        max_parallel: 4,
    }
}

impl Kr {
    /// `ai`: id and config (over `base_config`) of each `ai` block; `a.text` feeds all.
    pub fn new(kind: ModelKind, script: Value, ai: &[(&str, Value)]) -> Self {
        Self::with(kind, script, ai, 100_000)
    }

    pub fn with(kind: ModelKind, script: Value, ai: &[(&str, Value)], window: u64) -> Self {
        let fake = FakeModel::from_value(script);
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
        let store = Arc::new(MemStore::default());
        store.set("model:m1", API_KEY).unwrap();
        regs.push(secrets::provide(&ctx, store.clone()));
        let clock = Arc::new(FakeClock::new(T0));
        regs.push(keep::provide_clock(&ctx, clock.clone()));
        let def = model_def(kind, &fake.url, window);
        add_model(&Models::open(data.join("models.json")), def).unwrap();
        regs.extend(plugin::load(&ctx, &data.join("plugin")).unwrap());

        let mut blocks = vec![json!(
            { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] }
        )];
        let mut wires = vec![];
        for (id, over) in ai {
            blocks.push(json!({ "id": id, "kind": "ai", "config": base_config(over),
                "inputs": [{ "name": "ma", "type": "text" }],
                "outputs": [{ "name": "out", "type": "json" }] }));
            wires.push(json!({ "from": "a.text", "to": format!("{id}.ma") }));
        }
        let wf = json!({ "schema_version": 1, "blocks": blocks, "wires": wires });
        let wf_dir = dir.path().join("wf");
        fs::create_dir_all(&wf_dir).unwrap();
        fs::write(wf_dir.join("workflow.json"), wf.to_string()).unwrap();
        let engine = Engine::new(&wf_dir, ctx.clone()).unwrap();
        Kr {
            dir,
            engine,
            clock,
            fake,
            store,
            ctx,
            kind,
            _regs: regs,
        }
    }

    pub fn wf(&self) -> PathBuf {
        self.dir.path().join("wf")
    }

    pub fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    /// Closes the engine and opens the workflow again on the same context.
    pub fn reopen(&mut self) {
        let wf = self.wf();
        self.engine = Engine::new(&wf, self.ctx.clone()).unwrap();
    }

    /// Queues a job with `text` at `a` and runs the engine until nothing is left to run.
    pub fn go(&self, text: &str) -> String {
        let job = self.engine.trigger("a", Some(text), None).unwrap();
        self.drain();
        job
    }

    pub fn drain(&self) {
        while self.engine.step().unwrap() > 0 {}
    }

    /// Queues a job without running it.
    pub fn queue(&self, text: &str) -> String {
        self.engine.trigger("a", Some(text), None).unwrap()
    }

    pub fn events(&self, job: &str) -> Vec<Event> {
        events::read(&self.wf(), job).unwrap_or_default()
    }

    /// The events of `job` of the given `kind` tag, as json.
    pub fn of_kind(&self, job: &str, kind: &str) -> Vec<Value> {
        self.events(job)
            .iter()
            .map(|e| serde_json::to_value(e).unwrap())
            .filter(|v| v["kind"] == kind)
            .collect()
    }

    pub fn kinds(&self, job: &str) -> Vec<String> {
        let tag = |k: &EventKind| {
            serde_json::to_value(k).unwrap()["kind"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        self.events(job).iter().map(|e| tag(&e.kind)).collect()
    }

    /// The one `ai_keep` event of `job`: its `action` and `reason` (empty if none).
    pub fn keep_event(&self, job: &str) -> (String, String) {
        let all = self.of_kind(job, "ai_keep");
        assert_eq!(all.len(), 1, "one ai_keep expected: {all:?}");
        let text = |k: &str| all[0][k].as_str().unwrap_or_default().to_owned();
        (text("action"), text("reason"))
    }

    pub fn conv_path(&self, block: &str, key: &str) -> PathBuf {
        keep::conversation_path(&self.wf(), block, key)
    }

    pub fn conv(&self, block: &str, key: &str) -> Option<Value> {
        let bytes = fs::read(self.conv_path(block, key)).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub fn bodies(&self) -> Vec<Value> {
        self.fake.requests().into_iter().map(|r| r.body).collect()
    }

    pub fn out(&self, block: &str, job: &str) -> Value {
        let path = self.wf().join("workspaces").join(block).join(job);
        let bytes = fs::read(path.join("out/out/value.json")).unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    /// Rewrites the config of block `id`: keys of `over` are set, `null` removes a key.
    pub fn set_config(&mut self, id: &str, over: &Value) {
        let path = self.wf().join("workflow.json");
        let mut wf: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for b in wf["blocks"].as_array_mut().unwrap() {
            if b["id"] != id {
                continue;
            }
            let cfg = b["config"].as_object_mut().unwrap();
            for (k, v) in over.as_object().unwrap() {
                if v.is_null() {
                    cfg.remove(k);
                } else {
                    cfg.insert(k.clone(), v.clone());
                }
            }
        }
        wf["revision"] = json!(wf["revision"].as_u64().unwrap_or(0) + 1);
        fs::write(&path, wf.to_string()).unwrap();
        self.reopen();
    }
}

/// Texts of the messages of an `anthropic` or `openai` request body, one per message, in
/// order, as `(role, text)`; a tool result is `("tool", content)`.
pub fn texts(body: &Value) -> Vec<(String, String)> {
    let mut out = vec![];
    for m in body["messages"].as_array().cloned().unwrap_or_default() {
        let role = m["role"].as_str().unwrap_or_default().to_owned();
        match &m["content"] {
            Value::String(s) => out.push((role, s.clone())),
            Value::Array(parts) => {
                for p in parts {
                    match p["type"].as_str() {
                        Some("text") => {
                            out.push((role.clone(), p["text"].as_str().unwrap().into()))
                        }
                        Some("tool_result") => {
                            out.push(("tool".into(), p["content"].as_str().unwrap_or("").into()));
                        }
                        Some("tool_use") => {
                            out.push(("tool_use".into(), p["name"].as_str().unwrap().into()));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    out
}

pub fn map(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

pub fn clock_of(kr: &Kr) -> Arc<dyn Clock> {
    kr.clock.clone()
}

impl Kr {
    /// Writes `skills/<name>/SKILL.md`.
    pub fn skill(&self, name: &str, text: &str) {
        let dir = self.data().join("skills").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("SKILL.md"), text).unwrap();
    }
}

impl Kr {
    /// Like `go`, for a job that may fail: a failing block returns an error from `step`.
    pub fn try_go(&self, text: &str) -> String {
        let job = self.queue(text);
        self.drain_lenient();
        job
    }

    pub fn drain_lenient(&self) {
        while matches!(self.engine.step(), Ok(n) if n > 0) {}
    }

    /// Lets a paused block take its queue again (the job that failed runs again).
    pub fn retry(&self, block: &str) {
        self.engine.resume(block).unwrap();
        self.drain_lenient();
    }
}

/// The engine of a rig running on its own thread (`Engine::run`); stopped by `stop`.
pub struct Running {
    pub engine: Arc<Engine>,
    stop: Arc<std::sync::atomic::AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Running {
    pub fn stop(mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            h.join().unwrap();
        }
    }
}

impl Kr {
    /// Runs a second engine over the same workflow, on a thread, until `Running::stop`.
    /// The rig's own `engine` must not `step` meanwhile.
    pub fn run_bg(&self) -> Running {
        let engine = Arc::new(Engine::new(&self.wf(), self.ctx.clone()).unwrap());
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let handle = {
            let (engine, stop) = (Arc::clone(&engine), Arc::clone(&stop));
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_time()
                    .build()
                    .unwrap();
                let _ = rt.block_on(engine.run(stop));
            })
        };
        Running {
            engine,
            stop,
            handle: Some(handle),
        }
    }

    /// Whether `block` has finished `job` (its `done.json` is there).
    pub fn done(&self, block: &str, job: &str) -> bool {
        self.wf()
            .join("workspaces")
            .join(block)
            .join(job)
            .join("done.json")
            .exists()
    }

    /// Whether `block` started `job`.
    pub fn started(&self, block: &str, job: &str) -> bool {
        let events = self.events(job);
        events
            .iter()
            .any(|e| e.block == block && matches!(e.kind, EventKind::Started))
    }
}

/// Polls `cond` every 20 ms for up to `secs`; whether it held.
pub fn wait_until(secs: u64, mut cond: impl FnMut() -> bool) -> bool {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    while std::time::Instant::now() < until {
        if cond() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    cond()
}

impl Kr {
    /// The cache prices of tests.md "Quy ước chung": read 0.3, write 5 minutes 3.75, 1 hour 6.
    pub fn convention_prices(&self) {
        use ahw_core::ai::models::ModelOptions;
        let options = ModelOptions {
            price_cache_read: Some(0.3),
            price_cache_write_5m: Some(3.75),
            price_cache_write_1h: Some(6.0),
            ..ModelOptions::default()
        };
        let models = Models::open(self.data().join("models.json"));
        models
            .save_options(&std::collections::BTreeMap::from([(
                "m1".to_owned(),
                options,
            )]))
            .unwrap();
    }
}

// ---- G12 B3: keeping the cache warm -------------------------------------------------------

use ahw_core::ai::keepwarm::Keepwarm;

/// The turn J1 ends with a one hour cache write of 100 000 tokens.
pub fn j1_step() -> Value {
    json!({ "text": "xong", "tokens_in": 0, "tokens_out": 0,
            "cache_write": 100_000, "cache_write_1h": 100_000 })
}

/// What a ping gets: the whole prefix read from the cache, 0.03 USD at the convention prices.
pub fn read_step() -> Value {
    json!({ "text": "p", "tokens_in": 0, "tokens_out": 0, "cache_read": 100_000 })
}

/// A rig whose `ai1` keeps and keeps warm; `steps` follow J1's (the last repeats).
pub fn warm_rig(steps: Vec<Value>, over: Value) -> Kr {
    let mut cfg = json!({ "tools": null, "keepwarm": true });
    cfg.as_object_mut()
        .unwrap()
        .extend(over.as_object().unwrap().clone());
    let mut all = vec![j1_step()];
    all.extend(steps);
    let kr = Kr::new(
        ModelKind::Anthropic,
        json!({ "steps": all }),
        &[("ai1", cfg)],
    );
    kr.convention_prices();
    kr
}

impl Kr {
    /// A new `Keepwarm` over this workflow, as the app builds one (it reads the disk).
    pub fn kw(&self) -> Keepwarm {
        let wf = self.wf();
        Keepwarm::new(&self.ctx, move || vec![wf.clone()])
    }

    /// `tick` at `minutes` after the start of the fake clock (plus `extra_ms`).
    pub fn tick(&self, kw: &Keepwarm, minutes: u64, extra_ms: i64) {
        let at = (T0 + minutes * MIN) as i64 + extra_ms;
        self.clock.set(at as u64);
        kw.tick(at as u64);
    }

    /// The lines of `state/conversations/<block>/keepwarm.jsonl`.
    pub fn jsonl(&self, block: &str) -> Vec<Value> {
        let path = keep::module_dir(&self.wf(), block).join("keepwarm.jsonl");
        let text = fs::read_to_string(path).unwrap_or_default();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// The `event` and `reason` of each start and stop line.
    pub fn events_of(&self, block: &str) -> Vec<(String, String)> {
        let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_owned();
        let lines = self.jsonl(block);
        let lines = lines.iter().filter(|l| l["event"].is_string());
        lines
            .map(|l| (text(l, "event"), text(l, "reason")))
            .collect()
    }

    pub fn pings(&self, block: &str) -> Vec<Value> {
        self.jsonl(block)
            .into_iter()
            .filter(|l| l["event"].is_null())
            .collect()
    }

    /// The `keepwarm.reason` in the conversation file of key `D-1`.
    pub fn warm_reason(&self, block: &str) -> String {
        let conv = self.conv(block, "D-1").unwrap();
        conv["keepwarm"]["reason"]
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }

    /// Sets the model `m1` to take `n` calls at a time.
    pub fn set_parallel(&self, n: u32) {
        use ahw_core::command::update_model;
        let models = Models::open(self.data().join("models.json"));
        let mut def = models.list().unwrap().remove(0);
        def.max_parallel = n;
        update_model(&models, def).unwrap();
    }
}

/// `state/conversations/<block>` of the rig.
pub fn keep_dir(kr: &Kr, block: &str) -> PathBuf {
    keep::module_dir(&kr.wf(), block)
}

// ---- G12 B4: a `cli` model that goes on in a session -------------------------------------

impl Kr {
    /// The folder of the fake CLI: its sessions, its `calls.jsonl` and `replies.jsonl`.
    pub fn cli_dir(&self) -> PathBuf {
        self.dir.path().join("cli")
    }

    /// Turns the model `m1` into `ahw-test-plugin cli <mode> <dir>` (a CLI of its own store), with
    /// the way to go on in a session when `resume` is true, and the window `window`.
    pub fn make_cli(&self, mode: &str, resume: bool, window: u64) {
        use ahw_core::ai::models::ModelOptions;
        use ahw_core::command::update_model;
        fs::create_dir_all(self.cli_dir()).unwrap();
        let models = Models::open(self.data().join("models.json"));
        let mut def = models.list().unwrap().remove(0);
        def.kind = ModelKind::Cli;
        def.context_tokens = window;
        let dir = self.cli_dir().to_string_lossy().replace('\\', "/");
        def.endpoint = format!("\"{}\" cli {mode} \"{dir}\"", PLUGIN.replace('\\', "/"));
        update_model(&models, def).unwrap();
        let mut options = ModelOptions::default();
        if resume {
            options.resume_args = ["--resume", "{session}", "--fork-session"]
                .map(str::to_owned)
                .to_vec();
            options.session_field = Some("session_id".to_owned());
        }
        let prices = [("m1".to_owned(), options)];
        models
            .save_options(&std::collections::BTreeMap::from(prices))
            .unwrap();
    }

    /// What the fake CLI should answer on its 1st, 2nd... run, one json per run.
    pub fn cli_replies(&self, replies: &[Value]) {
        let text: Vec<String> = replies.iter().map(Value::to_string).collect();
        fs::create_dir_all(self.cli_dir()).unwrap();
        fs::write(self.cli_dir().join("replies.jsonl"), text.join("\n")).unwrap();
    }

    /// The runs of the fake CLI, in order: `args`, `stdin`, `resume`, `start_ms`, `end_ms`.
    pub fn cli_calls(&self) -> Vec<Value> {
        let text = fs::read_to_string(self.cli_dir().join("calls.jsonl")).unwrap_or_default();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    /// The arguments of run `n` after `cli <mode> <dir>`.
    pub fn cli_args(&self, n: usize) -> Vec<String> {
        let args = self.cli_calls()[n]["args"].as_array().unwrap().clone();
        args.iter()
            .skip(3)
            .map(|a| a.as_str().unwrap().to_owned())
            .collect()
    }
}

// ---- G12 B5: the block that ends a conversation --------------------------------------------

impl Kr {
    /// Adds a source `b` and a block `id` of kind `end_conversation` fed by it on port `ma`, and
    /// opens the workflow again.
    pub fn add_end(&mut self, id: &str, target: &str, key: &str) {
        let _ =
            ahw_core::registry::register_end_conversation(&self.ctx).map(|r| self._regs.push(r));
        let path = self.wf().join("workflow.json");
        let mut wf: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        wf["blocks"].as_array_mut().unwrap().extend([
            json!({ "id": "b", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] }),
            json!({ "id": id, "kind": "end_conversation",
                    "config": { "target": target, "key": key },
                    "inputs": [{ "name": "ma", "type": "text" }],
                    "outputs": [{ "name": "out", "type": "json" }] }),
        ]);
        wf["wires"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "from": "b.text", "to": format!("{id}.ma") }));
        wf["revision"] = json!(wf["revision"].as_u64().unwrap_or(0) + 1);
        fs::write(&path, wf.to_string()).unwrap();
        self.reopen();
    }

    /// Starts a job at `b` with `text` and runs the engine until nothing is left.
    pub fn go_end(&self, text: &str) -> String {
        let job = self.engine.trigger("b", Some(text), None).unwrap();
        self.drain();
        job
    }
}

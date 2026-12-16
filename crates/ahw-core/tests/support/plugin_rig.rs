//! Shared by the plugin install and removal tests.

use std::fs;
use std::path::Path;

pub fn block(kind: &str) -> String {
    format!("[[block]]\nkind = \"{kind}\"\ncommand = [\"x\"]\n")
}

pub fn tool(name: &str) -> String {
    format!("[[tool]]\nname = \"{name}\"\ndescription = \"d\"\ncommand = [\"x\"]\n")
}

/// A plugin folder `name` under `parent` holding `plugin.toml` and a script.
pub fn make(parent: &Path, name: &str, toml: &str) -> std::path::PathBuf {
    let d = parent.join(name);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("plugin.toml"), toml).unwrap();
    fs::write(d.join("run.py"), "print('{}')").unwrap();
    d
}

/// Files and folders under `dir`, sorted, as paths relative to it.
pub fn tree(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for e in fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            out.push(
                p.strip_prefix(base)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
            if p.is_dir() {
                walk(&p, base, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

// ---- G7: a workflow run by a `Host`, with a plugin whose listener is `ahw-test-plugin listen` ----

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::command::{Command as C, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::engine::BlockState;
use ahw_core::events::Event;
use ahw_core::host::Host;
use ahw_core::secrets::{self, MemStore, SecretStore};
use ahw_core::types::PortTypes;
use serde_json::{Value, json};

pub const TEST_PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
/// The secret setting `khoa` of the test plugin.
pub const SECRET: &str = "bi-mat-0123456789";

/// The manifest of the test plugin `p`: a listener run from `script.jsonl`, two settings
/// (one secret), a source block, a wait block and an ordinary block.
pub fn listen_toml(listen: &str) -> String {
    format!(
        r#"{listen}
[[setting]]
key = "ten"
label = "Tên"
kind = "text"
default = "abc"

[[setting]]
key = "khoa"
label = "Khóa"
kind = "secret"

[[block]]
kind = "ln-nguon"
source = true
outputs = [{{ name = "don", type = "json" }}, {{ name = "tep", type = "file" }}]
config = {{ nguon = "N1", so = 5 }}

[[block]]
kind = "ln-cho"
wait = true
inputs = [{{ name = "in", type = "json" }}]
outputs = [{{ name = "out", type = "json" }}]

[[block]]
kind = "ln-thuong"
command = ['{TEST_PLUGIN}', 'echo']
inputs = [{{ name = "in", type = "json" }}]
outputs = [{{ name = "in", type = "json" }}]
config = {{ tai_khoan = "AI" }}
"#
    )
}

/// `[listen]` that runs the scripted listener.
pub fn scripted() -> String {
    format!("[listen]\ncommand = ['{TEST_PLUGIN}', 'listen', 'script.jsonl']\n")
}

pub fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether process `pid` is still there.
pub fn alive(pid: u64) -> bool {
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).contains(&pid.to_string())
}

/// How many entries the folder `dir` holds; 0 when it is not there.
pub fn files_in(dir: &Path) -> usize {
    fs::read_dir(dir).map_or(0, Iterator::count)
}

fn json_lines(path: &Path) -> Vec<Value> {
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

pub struct ListenRig {
    pub tmp: tempfile::TempDir,
    pub ctx: Context,
    pub host: Host,
    pub ed: Editor,
    /// The plugin's registrations: drop them to switch the plugin off.
    pub plugin: Vec<Registration>,
    pub events: Arc<Mutex<Vec<Event>>>,
    _regs: Vec<Registration>,
}

impl ListenRig {
    /// A data folder with plugin `p` (manifest `toml`, listener `script`) and a workflow of
    /// `blocks`; the engine is not started yet.
    pub fn new(toml: &str, script: &[Value], blocks: Value) -> Self {
        Self::wired(toml, script, blocks, json!([]))
    }

    /// [`ListenRig::new`] with the listening test plugin and a source block `n1` whose two
    /// outputs go to `x`, a `process` block that runs `ahw-test-plugin <x_mode>`.
    pub fn sourced(script: &[Value], x_mode: &[&str]) -> Self {
        Self::limited(script, x_mode, json!({}))
    }

    /// [`ListenRig::sourced`] with `config` on the source block `n1`.
    pub fn limited(script: &[Value], x_mode: &[&str], config: Value) -> Self {
        let mut command = vec![TEST_PLUGIN];
        command.extend(x_mode);
        let ports = json!([{ "name": "don", "type": "json" }, { "name": "tep", "type": "file" }]);
        let blocks = json!([
            { "id": "n1", "kind": "ln-nguon", "outputs": ports, "config": config },
            { "id": "x", "kind": "process", "config": { "command": command },
              "inputs": ports, "outputs": ports },
        ]);
        let wires = json!([
            { "from": "n1.don", "to": "x.don" },
            { "from": "n1.tep", "to": "x.tep" },
        ]);
        Self::wired(&listen_toml(&scripted()), script, blocks, wires)
    }

    /// [`ListenRig::new`] with the listening test plugin and `a` (manual input) feeding `m`,
    /// a block of the plugin of `kind` with `config`, which feeds `y` (a `process` echo).
    pub fn through(script: &[Value], kind: &str, config: Value) -> Self {
        let port = |name: &str| json!([{ "name": name, "type": "json" }]);
        let out = if kind == "ln-cho" { "out" } else { "in" };
        let blocks = json!([
            { "id": "a", "kind": "manual_input", "outputs": port("text") },
            { "id": "m", "kind": kind, "config": config,
              "inputs": port("in"), "outputs": port(out) },
            { "id": "y", "kind": "process", "config": { "command": [TEST_PLUGIN, "echo"] },
              "inputs": port("in"), "outputs": port("in") },
        ]);
        let wires = json!([
            { "from": "a.text", "to": "m.in" },
            { "from": format!("m.{out}"), "to": "y.in" },
        ]);
        Self::wired(&listen_toml(&scripted()), script, blocks, wires)
    }

    /// Triggers `a` and waits until the job is parked at `m`; returns the job id.
    pub fn park(&self, text: &str) -> String {
        let job = self.host.trigger("a", Some(text), &[]).unwrap().remove(0);
        wait_until("the job to park", || self.parked("m", &job));
        job
    }

    /// Whether `job` waits for the plugin at `block`.
    pub fn parked(&self, block: &str, job: &str) -> bool {
        let marks = self.wf().join("state/parked").join(block);
        marks.join(format!("{job}.json")).exists()
    }

    /// Stops the listener by switching the plugin off, then switches it on again with a
    /// new script: the way a test sends lines that name a job id it only knows by now.
    pub fn relisten(&mut self, script: &[Value]) {
        let n = self.starts().len();
        if n > 0 {
            let pid = self.pid(n);
            self.plugin.clear();
            wait_until("the listener to stop", || !alive(pid));
        } else {
            self.plugin.clear();
        }
        self.script(script);
        self.load();
        self.pid(n + 1);
    }

    /// The lines the listener got since line `from`, once there are `n` of them.
    pub fn wait_since(&self, from: usize, n: usize) -> Vec<Value> {
        self.wait_received(from + n).split_off(from)
    }

    /// The kinds of the events of `job`, in order.
    pub fn kinds(&self, job: &str) -> Vec<ahw_core::events::EventKind> {
        let events = ahw_core::events::read(&self.wf(), job).unwrap_or_default();
        events.into_iter().map(|e| e.kind).collect()
    }

    /// [`ListenRig::new`] with `wires` between the blocks.
    pub fn wired(toml: &str, script: &[Value], blocks: Value, wires: Value) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let wf = tmp.path().join("wf");
        fs::create_dir_all(&wf).unwrap();
        let flow = json!({ "schema_version": 1, "blocks": blocks, "wires": wires });
        fs::write(wf.join("workflow.json"), flow.to_string()).unwrap();
        let ctx = Context::new();
        let mut regs = ahw_core::registry::register_builtins(&ctx).unwrap();
        let store = Arc::new(MemStore::default());
        store
            .set(&ahw_core::plugin_settings::secret_name("p", "khoa"), SECRET)
            .unwrap();
        regs.push(secrets::provide(&ctx, store));
        let events = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&events);
        regs.push(ctx.listen(move |e| seen.lock().unwrap().push(e.clone())));
        let mut rig = Self {
            ed: Editor::open(&wf, ctx.clone(), PortTypes::default()).unwrap(),
            host: Host::new(&wf, ctx.clone()),
            tmp,
            ctx,
            plugin: Vec::new(),
            events,
            _regs: regs,
        };
        fs::create_dir_all(rig.plugin_dir()).unwrap();
        fs::write(rig.plugin_dir().join("plugin.toml"), toml).unwrap();
        rig.script(script);
        rig.load();
        // Opened again now that the plugin's block types are known.
        rig.ed = Editor::open(&rig.wf(), rig.ctx.clone(), PortTypes::default()).unwrap();
        rig
    }

    /// Keeps `reg` registered for as long as the rig lives.
    pub fn keep(&mut self, reg: Registration) {
        self._regs.push(reg);
    }

    pub fn wf(&self) -> PathBuf {
        self.tmp.path().join("wf")
    }

    pub fn plugin_dir(&self) -> PathBuf {
        self.tmp.path().join("plugins").join("p")
    }

    /// Replaces the listener's script; the next start of the listener runs it.
    pub fn script(&self, steps: &[Value]) {
        let text: String = steps.iter().map(|s| format!("{s}\n")).collect();
        fs::write(self.plugin_dir().join("script.jsonl"), text).unwrap();
    }

    /// Switches the plugin on.
    pub fn load(&mut self) {
        self.plugin = ahw_core::plugin::load_info(&self.ctx, &self.plugin_dir())
            .unwrap()
            .regs;
    }

    /// Every line the listener got, over all its starts, in order.
    pub fn received(&self) -> Vec<Value> {
        json_lines(&self.plugin_dir().join("received.jsonl"))
    }

    /// One `{ pid, cwd, settings }` per start of the listener.
    pub fn starts(&self) -> Vec<Value> {
        json_lines(&self.plugin_dir().join("starts.jsonl"))
    }

    /// Waits for start number `n` (from 1) of the listener and returns its pid.
    pub fn pid(&self, n: usize) -> u64 {
        wait_until(&format!("listener start {n}"), || self.starts().len() >= n);
        self.starts()[n - 1]["pid"].as_u64().unwrap()
    }

    /// Waits until the listener got `n` lines and returns them.
    pub fn wait_received(&self, n: usize) -> Vec<Value> {
        wait_until(&format!("{n} lines at the listener"), || {
            self.received().len() >= n
        });
        self.received()
    }

    /// How many lines of type `kind` the listener got.
    pub fn count(&self, kind: &str) -> usize {
        let got = self.received();
        got.iter().filter(|l| l.get(kind).is_some()).count()
    }

    /// Waits until the listener got `n` lines of type `kind`.
    pub fn wait_count(&self, kind: &str, n: usize) {
        wait_until(&format!("{n} `{kind}` lines"), || self.count(kind) >= n);
    }

    /// How many jobs are queued or taken at `block` now.
    pub fn at(&self, block: &str) -> usize {
        files_in(&self.wf().join("state/queues").join(block))
            + files_in(&self.wf().join("state/inflight").join(block))
    }

    /// How many jobs wait in the queue of `block`.
    pub fn queued(&self, block: &str) -> usize {
        files_in(&self.wf().join("state/queues").join(block))
    }

    /// The job made for `key` by a `job` line.
    pub fn job_of(&self, key: &str) -> Option<String> {
        let runs = fs::read_dir(self.wf().join("runs")).ok()?;
        runs.flatten().find_map(|e| {
            let origin = fs::read(e.path().join("origin.json")).ok()?;
            let origin: Value = serde_json::from_slice(&origin).ok()?;
            (origin["key"] == key).then(|| e.file_name().to_string_lossy().into_owned())
        })
    }

    /// When `block` started and finished `job`, in milliseconds.
    pub fn ran(&self, block: &str, job: &str) -> (u64, u64) {
        use ahw_core::events::EventKind;
        let events = ahw_core::events::read(&self.wf(), job).unwrap_or_default();
        let at = |kind: EventKind| {
            let hit = events.iter().find(|e| e.block == block && e.kind == kind);
            hit.map_or(0, |e| e.time_ms)
        };
        (at(EventKind::Started), at(EventKind::Finished))
    }

    /// The jobs that have a workspace at `block`, oldest first.
    pub fn jobs_at(&self, block: &str) -> Vec<String> {
        let dir = fs::read_dir(self.wf().join("workspaces").join(block));
        let names = dir.into_iter().flatten().flatten();
        let mut jobs: Vec<String> = names
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        jobs.sort();
        jobs
    }

    /// Whether `block` has finished `job`.
    pub fn done(&self, block: &str, job: &str) -> bool {
        let ws = self.wf().join("workspaces").join(block).join(job);
        ws.join("done.json").exists()
    }

    pub fn log(&self) -> String {
        let bytes = fs::read(self.wf().join("runs/listen/p.log")).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    pub fn state(&self, block: &str) -> BlockState {
        match fs::read(self.wf().join("state/blocks").join(format!("{block}.json"))) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap(),
            Err(_) => BlockState::Running,
        }
    }

    pub fn add(&mut self, kind: &str) -> String {
        let (kind, position) = (
            kind.to_owned(),
            ahw_core::model::Position { x: 0.0, y: 0.0 },
        );
        self.ed.apply(C::AddBlock { kind, position }).unwrap();
        self.ed.workflow().blocks.last().unwrap().id.clone()
    }

    pub fn remove(&mut self, id: &str) {
        self.ed.apply(C::RemoveBlock { id: id.to_owned() }).unwrap();
    }

    pub fn set_config(&mut self, id: &str, config: Value) {
        let id = id.to_owned();
        self.ed.apply(C::SetBlockConfig { id, config }).unwrap();
    }
}

impl Drop for ListenRig {
    fn drop(&mut self) {
        let _ = self.host.stop();
    }
}

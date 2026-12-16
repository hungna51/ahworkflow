//! QA gaps beyond V9-01..05: a job in flight ends by the config it started
//! with, a bad `workflow.json` keeps the running one, a block removed while
//! running does not stop the engine, and `concurrency` can go down.
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::command::{Command as C, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::engine::Engine;
use ahw_core::host::{Host, Status};
use ahw_core::model::Position;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use ahw_core::types::PortTypes;
use serde_json::{Map, Value, json};
use tempfile::TempDir;

type Run = Arc<dyn Fn(&registry::RunInput) -> Result<Map<String, Value>, String> + Send + Sync>;

fn block_type(kind: &str, config: Value, run: Run) -> BlockType {
    BlockType {
        kind: kind.to_owned(),
        inputs: vec![Port::new("in", "json")],
        outputs: vec![Port::new("out", "json")],
        config: config.as_object().cloned().unwrap_or_default(),
        run,
    }
}

/// Waits for `release`, then outputs its `tag` config.
fn gate(release: Arc<AtomicBool>) -> BlockType {
    let run: Run = Arc::new(move |input| {
        while !release.load(Ordering::Relaxed) {
            thread::sleep(Duration::from_millis(5));
        }
        let tag = input.config.get("tag").cloned().unwrap_or(Value::Null);
        Ok(Map::from_iter([("out".to_owned(), tag)]))
    });
    block_type("gate", json!({ "tag": "default" }), run)
}

fn count(active: Arc<AtomicUsize>, most: Arc<AtomicUsize>, release: Arc<AtomicBool>) -> BlockType {
    let run: Run = Arc::new(move |_| {
        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
        most.fetch_max(now, Ordering::SeqCst);
        while !release.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(120));
        active.fetch_sub(1, Ordering::SeqCst);
        Ok(Map::from_iter([("out".to_owned(), json!("ok"))]))
    });
    block_type("count", json!({}), run)
}

struct Fx {
    tmp: TempDir,
    host: Host,
    ed: Editor,
    _regs: Vec<Registration>,
}

impl Fx {
    fn new(extra: Vec<BlockType>) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let wf = json!({ "schema_version": 1, "blocks": [
            { "id": "src", "kind": "manual_input",
              "outputs": [{ "name": "text", "type": "json" }] },
            { "id": "x", "kind": "manual_input",
              "outputs": [{ "name": "text", "type": "json" }] },
        ], "wires": [] });
        fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
        let ctx = Context::new();
        let mut regs = registry::register_builtins(&ctx).unwrap();
        for ty in extra {
            regs.push(registry::register(&ctx, ty).unwrap());
        }
        let ed = Editor::open(tmp.path(), ctx.clone(), PortTypes::default()).unwrap();
        let host = Host::new(tmp.path(), ctx);
        host.start().unwrap();
        Self {
            tmp,
            host,
            ed,
            _regs: regs,
        }
    }
    fn dir(&self) -> &Path {
        self.tmp.path()
    }
    fn add(&mut self, kind: &str) -> String {
        let position = Position { x: 0.0, y: 0.0 };
        let kind = kind.to_owned();
        self.ed.apply(C::AddBlock { kind, position }).unwrap();
        self.ed.workflow().blocks.last().unwrap().id.clone()
    }
    fn wait_done(&self, block: &str, job: &str) {
        let path = self
            .dir()
            .join(format!("workspaces/{block}/{job}/done.json"));
        wait_until(&format!("{block} to finish {job}"), || path.exists());
    }
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn qa_an_inflight_job_ends_by_the_config_it_started_with() {
    let release = Arc::new(AtomicBool::new(false));
    let mut fx = Fx::new(vec![gate(Arc::clone(&release))]);
    let g = fx.add("gate");
    fx.ed
        .apply(C::SetBlockConfig {
            id: g.clone(),
            config: json!({ "tag": "old" }),
        })
        .unwrap();
    let job = fx.host.trigger(&g, Some("go"), &[]).unwrap().remove(0);
    let q = Queue::open(fx.dir(), &g).unwrap();
    wait_until("the job to be taken", || !q.inflight().unwrap().is_empty());
    fx.ed
        .apply(C::SetBlockConfig {
            id: g.clone(),
            config: json!({ "tag": "new" }),
        })
        .unwrap();
    // Let the engine see the edit before the job ends.
    thread::sleep(Duration::from_millis(300));
    release.store(true, Ordering::Relaxed);
    fx.wait_done(&g, &job);
    let out = fx
        .dir()
        .join(format!("workspaces/{g}/{job}/out/out/value.json"));
    assert_eq!(fs::read_to_string(out).unwrap(), "\"old\"");
    let next = fx.host.trigger(&g, Some("go"), &[]).unwrap().remove(0);
    fx.wait_done(&g, &next);
    let out = fx
        .dir()
        .join(format!("workspaces/{g}/{next}/out/out/value.json"));
    assert_eq!(fs::read_to_string(out).unwrap(), "\"new\"");
    fx.host.stop().unwrap();
}

#[test]
fn qa_a_bad_workflow_file_keeps_the_running_one_and_a_good_edit_recovers() {
    let mut fx = Fx::new(vec![]);
    let path = fx.dir().join("workflow.json");
    let good = fs::read_to_string(&path).unwrap();
    // Not json, then json that fails validation (wire to a block that is not there).
    fs::write(&path, "{ not json").unwrap();
    thread::sleep(Duration::from_millis(200));
    let mut bad: Value = serde_json::from_str(&good).unwrap();
    bad["revision"] = json!(9);
    bad["wires"] = json!([{ "from": "src.text", "to": "ghost.in" }]);
    fs::write(&path, bad.to_string()).unwrap();
    thread::sleep(Duration::from_millis(200));
    // `trigger` reads the file itself, so only the engine's own state is checked.
    assert_eq!(fx.host.status(), Status::Running);
    // The editor writes its own copy over the bad file; the engine takes it up.
    let y = fx.add("manual_input");
    let job = fx.host.trigger(&y, Some("go"), &[]).unwrap().remove(0);
    fx.wait_done(&y, &job);
    assert_eq!(fx.host.status(), Status::Running);
    fx.host.stop().unwrap();
}

#[test]
fn qa_a_block_removed_while_running_does_not_stop_the_engine() {
    let mut fx = Fx::new(vec![]);
    fx.ed.apply(C::RemoveBlock { id: "x".into() }).unwrap();
    thread::sleep(Duration::from_millis(300));
    assert_eq!(fx.host.status(), Status::Running);
    assert!(fx.host.trigger("x", Some("go"), &[]).is_err());
    let job = fx.host.trigger("src", Some("go"), &[]).unwrap().remove(0);
    fx.wait_done("src", &job);
    assert_eq!(
        Engine::open(fx.dir()).unwrap().job_revision(&job).unwrap(),
        1
    );
    fx.host.stop().unwrap();
}

#[test]
fn qa_lowering_concurrency_applies_to_new_takes() {
    let (active, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let release = Arc::new(AtomicBool::new(false));
    let mut fx = Fx::new(vec![count(
        Arc::clone(&active),
        Arc::clone(&most),
        Arc::clone(&release),
    )]);
    let c = fx.add("count");
    let set = |fx: &mut Fx, n: u64| {
        let config = json!({ "concurrency": n });
        fx.ed
            .apply(C::SetBlockConfig {
                id: c.clone(),
                config,
            })
            .unwrap();
    };
    set(&mut fx, 3);
    fx.host.pause(&c).unwrap();
    thread::sleep(Duration::from_millis(200));
    let jobs: Vec<_> = (0..3)
        .map(|_| fx.host.trigger(&c, Some("go"), &[]).unwrap().remove(0))
        .collect();
    fx.host.resume(&c).unwrap();
    wait_until("3 concurrent jobs", || active.load(Ordering::SeqCst) == 3);
    assert_eq!(most.load(Ordering::SeqCst), 3);
    release.store(true, Ordering::SeqCst);
    jobs.iter().for_each(|j| fx.wait_done(&c, j));

    most.store(0, Ordering::SeqCst);
    set(&mut fx, 1);
    thread::sleep(Duration::from_millis(300));
    let jobs: Vec<_> = (0..3)
        .map(|_| fx.host.trigger(&c, Some("go"), &[]).unwrap().remove(0))
        .collect();
    jobs.iter().for_each(|j| fx.wait_done(&c, j));
    assert_eq!(most.load(Ordering::SeqCst), 1);
    fx.host.stop().unwrap();
}

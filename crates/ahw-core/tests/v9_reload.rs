//! V9: a running engine picks up edits to the workflow (G2 tests.md, V9-01 to
//! V9-05). Each test runs a `Host` and edits through an `Editor` that shares
//! its `Context`, as the app does.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::command::{Command as C, CommandError, Editor};
use ahw_core::context::{Context, Registration};
use ahw_core::engine::{BlockState, Engine};
use ahw_core::host::{Host, Status};
use ahw_core::model::Position;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::{EngineLock, Queue};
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

/// Outputs its own `tag` config, so the output says which config ran.
fn tag() -> BlockType {
    let run: Run = Arc::new(|input| {
        let tag = input.config.get("tag").cloned().unwrap_or(Value::Null);
        Ok(Map::from_iter([("out".to_owned(), tag)]))
    });
    block_type("tag", json!({ "tag": "default" }), run)
}

struct Fx {
    tmp: TempDir,
    host: Host,
    ed: Editor,
    _regs: Vec<Registration>,
}

impl Fx {
    /// `src` (manual input) feeds `x` (a `tag` block); `extra` types are registered too.
    fn new(extra: Vec<BlockType>, x_config: Value) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let wf = json!({ "schema_version": 1, "blocks": [
            { "id": "src", "kind": "manual_input",
              "outputs": [{ "name": "text", "type": "json" }] },
            { "id": "x", "kind": "tag", "config": x_config,
              "inputs": [{ "name": "in", "type": "json" }],
              "outputs": [{ "name": "out", "type": "json" }] },
        ], "wires": [{ "from": "src.text", "to": "x.in" }] });
        fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
        let ctx = Context::new();
        let mut regs = registry::register_builtins(&ctx).unwrap();
        for ty in std::iter::once(tag()).chain(extra) {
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

    fn set_config(&mut self, id: &str, config: Value) {
        let id = id.to_owned();
        self.ed.apply(C::SetBlockConfig { id, config }).unwrap();
    }

    fn trigger(&self, block: &str) -> String {
        self.host.trigger(block, Some("go"), &[]).unwrap().remove(0)
    }

    fn done(&self, block: &str, job: &str) -> bool {
        let path = format!("workspaces/{block}/{job}/done.json");
        self.dir().join(path).exists()
    }

    fn wait_done(&self, block: &str, job: &str) {
        wait_until(&format!("`{block}` to finish {job}"), || {
            self.done(block, job)
        });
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
fn v9_01_a_job_goes_through_a_block_and_wire_added_while_running() {
    let mut fx = Fx::new(vec![], json!({}));
    let y = fx.add("tag");
    fx.set_config(&y, json!({ "tag": "added" }));
    fx.ed
        .apply(C::Connect {
            from: "x.out".into(),
            to: format!("{y}.in"),
        })
        .unwrap();

    let job = fx.trigger("src");
    fx.wait_done(&y, &job);
    let out = fx
        .dir()
        .join(format!("workspaces/{y}/{job}/out/out/value.json"));
    assert_eq!(fs::read_to_string(out).unwrap(), "\"added\"");
    assert_eq!(fx.host.status(), Status::Running);
    fx.host.stop().unwrap();
}

#[test]
fn v9_02_an_inflight_job_is_not_interrupted_by_an_edit() {
    let release = Arc::new(AtomicBool::new(false));
    let gate = {
        let release = Arc::clone(&release);
        let run: Run = Arc::new(move |_| {
            while !release.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(5));
            }
            Ok(Map::from_iter([("out".to_owned(), json!("late"))]))
        });
        block_type("gate", json!({}), run)
    };
    let mut fx = Fx::new(vec![gate], json!({}));
    let g = fx.add("gate");
    let job = fx.trigger(&g);
    let queue = Queue::open(fx.dir(), &g).unwrap();
    wait_until("the job to be taken", || {
        !queue.inflight().unwrap().is_empty()
    });

    fx.set_config("x", json!({ "tag": "edited" }));
    fx.add("tag");
    thread::sleep(Duration::from_millis(300));
    assert_eq!(queue.inflight().unwrap(), std::slice::from_ref(&job));
    assert!(!fx.done(&g, &job));

    release.store(true, Ordering::Relaxed);
    fx.wait_done(&g, &job);
    let engine = Engine::open(fx.dir()).unwrap();
    assert_eq!(engine.block_state(&g).unwrap(), BlockState::Running);
    fx.host.stop().unwrap();
}

#[test]
fn v9_03_a_block_added_while_running_has_its_own_loop() {
    let mut fx = Fx::new(vec![], json!({}));
    let y = fx.add("tag");
    // Nothing wires into `y`: only a loop of its own can take this job.
    let job = fx.trigger(&y);
    fx.wait_done(&y, &job);
    fx.host.stop().unwrap();
}

/// Counts how many jobs run at once; waits for `want` of them to overlap.
fn probe(active: Arc<AtomicUsize>, most: Arc<AtomicUsize>) -> BlockType {
    let run: Run = Arc::new(move |input| {
        let want = input
            .config
            .get("want")
            .and_then(Value::as_u64)
            .unwrap_or(1) as usize;
        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
        most.fetch_max(now, Ordering::SeqCst);
        let end = Instant::now() + Duration::from_secs(3);
        while active.load(Ordering::SeqCst) < want && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
        thread::sleep(Duration::from_millis(50));
        active.fetch_sub(1, Ordering::SeqCst);
        Ok(Map::from_iter([("out".to_owned(), json!("ok"))]))
    });
    block_type("probe", json!({}), run)
}

#[test]
fn v9_04_new_concurrency_and_retry_apply_to_new_jobs() {
    let (active, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let tries = Arc::new(Mutex::new(Vec::<String>::new()));
    let flaky = {
        let tries = Arc::clone(&tries);
        let run: Run = Arc::new(move |input| {
            let mut tries = tries.lock().unwrap();
            tries.push(input.job.to_owned());
            if tries.iter().filter(|j| *j == input.job).count() < 2 {
                return Err("first try fails".to_owned());
            }
            Ok(Map::from_iter([("out".to_owned(), json!("ok"))]))
        });
        block_type("flaky", json!({}), run)
    };
    let mut fx = Fx::new(vec![probe(active, Arc::clone(&most)), flaky], json!({}));

    let p = fx.add("probe");
    fx.set_config(&p, json!({ "concurrency": 1, "want": 1 }));
    let jobs: Vec<_> = (0..3).map(|_| fx.trigger(&p)).collect();
    jobs.iter().for_each(|j| fx.wait_done(&p, j));
    assert_eq!(most.load(Ordering::SeqCst), 1);

    fx.set_config(&p, json!({ "concurrency": 3, "want": 3 }));
    let jobs: Vec<_> = (0..3).map(|_| fx.trigger(&p)).collect();
    jobs.iter().for_each(|j| fx.wait_done(&p, j));
    assert_eq!(most.load(Ordering::SeqCst), 3);

    let f = fx.add("flaky");
    fx.set_config(&f, json!({ "retry": 1 }));
    let job = fx.trigger(&f);
    fx.wait_done(&f, &job);
    assert_eq!(fx.host.status(), Status::Running);
    fx.host.stop().unwrap();
}

#[test]
fn v9_05_a_rejected_command_leaves_the_engine_as_it_was() {
    let mut fx = Fx::new(vec![], json!({}));
    let before = fs::read(fx.dir().join("workflow.json")).unwrap();

    let position = Position { x: 0.0, y: 0.0 };
    let unknown = fx.ed.apply(C::AddBlock {
        kind: "no_such_kind".into(),
        position,
    });
    assert!(matches!(unknown, Err(CommandError::UnknownKind(_))));
    let wrong_type = fx.ed.apply(C::Connect {
        from: "x.out".into(),
        to: "src.nowhere".into(),
    });
    assert!(wrong_type.is_err());
    assert_eq!(fs::read(fx.dir().join("workflow.json")).unwrap(), before);

    let job = fx.trigger("src");
    fx.wait_done("x", &job);
    let engine = Engine::open(fx.dir()).unwrap();
    assert_eq!(engine.job_revision(&job).unwrap(), 0);
    assert_eq!(fx.host.status(), Status::Running);
    fx.host.stop().unwrap();
}

#[test]
fn v9_06_a_lock_held_by_someone_else_still_refuses_edits() {
    let mut fx = Fx::new(vec![], json!({}));
    fx.host.stop().unwrap();
    let _held = EngineLock::acquire(fx.dir()).unwrap();
    let position = Position { x: 0.0, y: 0.0 };
    let result = fx.ed.apply(C::AddBlock {
        kind: "tag".into(),
        position,
    });
    assert!(matches!(result, Err(CommandError::LockedElsewhere)));
}

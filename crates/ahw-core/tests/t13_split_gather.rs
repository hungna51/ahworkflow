//! T13: `split` makes child jobs `<job>.<n>`; `merge` in gather mode waits for
//! all of them and hands the parent job one package, in order.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use ahw_core::context::{Context, Registration};
use ahw_core::engine::{BlockState, Engine};
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use serde_json::{Map, Value, json};

fn port(n: &str, ty: &str) -> Value {
    json!({ "name": n, "type": ty })
}

/// Hands its input on unchanged, after `work(item)`; fails while `fail` is set
/// and the item is 3.
fn pass(work: impl Fn(&Value) + Send + Sync + 'static, fail: Arc<AtomicBool>) -> BlockType {
    BlockType {
        kind: "pass".to_owned(),
        inputs: vec![Port::new("in", "json")],
        outputs: vec![Port::new("out", "json")],
        config: Map::new(),
        run: Arc::new(move |input| {
            let item = input.inputs.get("in").cloned().unwrap_or(Value::Null);
            if item == json!(3) && fail.load(Ordering::SeqCst) {
                return Err("item 3 is broken".to_owned());
            }
            work(&item);
            Ok(Map::from_iter([("out".to_owned(), item)]))
        }),
    }
}

struct Setup {
    tmp: tempfile::TempDir,
    engine: Engine,
    _regs: Vec<Registration>,
}

/// `src -> s (split) -> p (pass) -> m (merge, gather)`; without `gather`
/// there is no `m` and `p` is the last block.
fn setup(gather: bool, p_config: Value, pass: BlockType) -> Setup {
    let mut blocks = vec![
        json!({ "id": "src", "kind": "manual_input", "outputs": [port("text", "json")] }),
        json!({ "id": "s", "kind": "split",
            "inputs": [port("in", "json")], "outputs": [port("item", "json")] }),
        json!({ "id": "p", "kind": "pass", "config": p_config,
            "inputs": [port("in", "json")], "outputs": [port("out", "json")] }),
    ];
    let mut wires = vec![
        json!({ "from": "src.text", "to": "s.in" }),
        json!({ "from": "s.item", "to": "p.in" }),
    ];
    if gather {
        blocks.push(
            json!({ "id": "m", "kind": "merge", "config": { "mode": "gather" },
            "inputs": [port("in", "json")], "outputs": [port("out", "json")] }),
        );
        wires.push(json!({ "from": "p.out", "to": "m.in" }));
    }
    let wf = json!({ "schema_version": 1, "blocks": blocks, "wires": wires });
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register(&ctx, pass).unwrap());
    let engine = Engine::new(tmp.path(), ctx).unwrap();
    Setup {
        tmp,
        engine,
        _regs: regs,
    }
}

fn plain() -> BlockType {
    pass(|_| {}, Arc::new(AtomicBool::new(false)))
}

fn ws(wf: &Path, block: &str, job: &str) -> PathBuf {
    wf.join("workspaces").join(block).join(job)
}

fn queued(wf: &Path, block: &str) -> Vec<String> {
    Queue::open(wf, block).unwrap().jobs().unwrap()
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

/// Steps until nothing is left to run or a block fails.
fn drain(engine: &Engine) {
    while let Ok(n) = engine.step() {
        if n == 0 {
            break;
        }
    }
}

fn numbers(n: u64) -> String {
    json!((1..=n).collect::<Vec<_>>()).to_string()
}

#[test]
fn t13_01_array_becomes_one_child_job_per_element() {
    let s = setup(true, json!({}), plain());
    let wf = s.tmp.path();
    let job = s.engine.trigger("src", Some(&numbers(10)), None).unwrap();
    s.engine.step().unwrap(); // src
    s.engine.step().unwrap(); // split

    let children: Vec<String> = (1..=10).map(|n| format!("{job}.{n}")).collect();
    assert_eq!(queued(wf, "p"), children);
    for (n, child) in children.iter().enumerate() {
        let got = read_json(&ws(wf, "p", child).join("in/in/value.json"));
        assert_eq!(got, json!(n + 1));
    }
}

#[test]
fn t13_01_folder_becomes_one_child_job_per_file_in_name_order() {
    let src = tempfile::tempdir().unwrap();
    for name in ["b.txt", "c.txt", "a.txt"] {
        fs::write(src.path().join(name), name).unwrap();
    }
    let dest = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "src", "kind": "manual_input", "outputs": [port("file", "file")] },
        { "id": "s", "kind": "split",
          "inputs": [port("in", "file")], "outputs": [port("item", "file")] },
        { "id": "w", "kind": "write_files", "config": { "dir": dest.path() },
          "inputs": [port("in", "file")] },
    ], "wires": [
        { "from": "src.file", "to": "s.in" },
        { "from": "s.item", "to": "w.in" },
    ]});
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let engine = Engine::open(tmp.path()).unwrap();
    let job = engine.trigger("src", None, Some(src.path())).unwrap();
    engine.step().unwrap(); // src
    engine.step().unwrap(); // split

    let children: Vec<String> = (1..=3).map(|n| format!("{job}.{n}")).collect();
    assert_eq!(queued(tmp.path(), "w"), children);
    for (child, name) in children.iter().zip(["a.txt", "b.txt", "c.txt"]) {
        let file = ws(tmp.path(), "w", child).join("in/in").join(name);
        assert_eq!(fs::read_to_string(file).unwrap(), name);
    }
    drain(&engine);
    for name in ["a.txt", "b.txt", "c.txt"] {
        assert!(dest.path().join(name).exists(), "{name}");
    }
}

#[test]
fn t13_02_gather_merges_in_order_when_children_finish_out_of_order() {
    // Item n sleeps (10 - n) steps of 60 ms, so item 10 finishes first.
    let finished = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&finished);
    let work = move |item: &Value| {
        let n = item.as_u64().unwrap();
        thread::sleep(Duration::from_millis((10 - n) * 60));
        log.lock().unwrap().push(n);
    };
    let s = setup(
        true,
        json!({ "concurrency": 10 }),
        pass(work, Arc::new(AtomicBool::new(false))),
    );
    let wf = s.tmp.path().to_owned();
    let job = s.engine.trigger("src", Some(&numbers(10)), None).unwrap();

    let stop = Arc::new(AtomicBool::new(false));
    let handle = {
        let (engine, stop) = (s.engine, Arc::clone(&stop));
        thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .unwrap();
            rt.block_on(Arc::new(engine).run(stop)).unwrap();
        })
    };
    let done = ws(&wf, "m", &job).join("done.json");
    let end = Instant::now() + Duration::from_secs(20);
    while !done.exists() {
        assert!(Instant::now() < end, "the merge never ran");
        thread::sleep(Duration::from_millis(20));
    }
    stop.store(true, Ordering::SeqCst);
    handle.join().unwrap();

    let order = finished.lock().unwrap().clone();
    assert_ne!(order, (1..=10).collect::<Vec<_>>(), "children ran in order");
    let out = read_json(&ws(&wf, "m", &job).join("out/out/value.json"));
    assert_eq!(out, json!((1..=10).collect::<Vec<_>>()));
}

#[test]
fn t13_03_empty_list_has_no_children_and_the_merge_gets_an_empty_package() {
    let s = setup(true, json!({}), plain());
    let wf = s.tmp.path();
    let job = s.engine.trigger("src", Some("[]"), None).unwrap();
    drain(&s.engine);

    assert!(!wf.join("workspaces/p").exists(), "no child job should run");
    let out = read_json(&ws(wf, "m", &job).join("out/out/value.json"));
    assert_eq!(out, json!([]));
    assert!(ws(wf, "m", &job).join("done.json").exists());
}

#[test]
fn t13_04_split_without_a_gather_merge_only_warns() {
    let s = setup(false, json!({}), plain());
    let wf = s.tmp.path();
    let check = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .arg("validate")
        .arg(wf)
        .output()
        .unwrap();
    assert!(check.status.success(), "{check:?}");
    let err = String::from_utf8_lossy(&check.stderr);
    assert!(err.contains("warning") && err.contains("`s`"), "{err}");

    let job = s.engine.trigger("src", Some(&numbers(3)), None).unwrap();
    drain(&s.engine);
    for n in 1..=3 {
        let done = ws(wf, "p", &format!("{job}.{n}")).join("done.json");
        assert!(done.exists(), "child {n} did not reach the last block");
    }
}

#[test]
fn t13_05_a_failed_child_pauses_its_block_and_the_merge_keeps_waiting() {
    let fail = Arc::new(AtomicBool::new(true));
    let s = setup(true, json!({}), pass(|_| {}, Arc::clone(&fail)));
    let wf = s.tmp.path();
    let job = s.engine.trigger("src", Some(&numbers(5)), None).unwrap();
    drain(&s.engine);

    assert!(matches!(
        s.engine.block_state("p").unwrap(),
        BlockState::PausedError { .. }
    ));
    assert!(queued(wf, "m").is_empty());
    assert!(!ws(wf, "m", &job).join("done.json").exists());

    fail.store(false, Ordering::SeqCst);
    s.engine.resume("p").unwrap();
    drain(&s.engine);

    let out = read_json(&ws(wf, "m", &job).join("out/out/value.json"));
    assert_eq!(out, json!([1, 2, 3, 4, 5]));
}

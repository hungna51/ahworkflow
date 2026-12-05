//! T6: one job through the blocks: trigger, step, move/copy delivery.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::events;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use serde_json::{Map, Value, json};

const DATA: &[u8] = b"\x00\r\n\xff caf\xc3\xa9\n";

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

fn source() -> Value {
    json!({ "id": "a", "kind": "manual_input", "outputs": [
        { "name": "text", "type": "text" }, { "name": "file", "type": "file" }] })
}

fn sink(id: &str, dir: &Path) -> Value {
    json!({ "id": id, "kind": "write_files", "config": { "dir": path(dir) },
        "inputs": [{ "name": "in", "type": "file" }] })
}

/// A workflow folder holding `blocks` and `wires`, plus a data file to send.
fn workflow(blocks: Vec<Value>, wires: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let wires: Vec<Value> = wires
        .iter()
        .map(|(f, t)| json!({ "from": f, "to": t }))
        .collect();
    let wf = json!({ "schema_version": 1, "blocks": blocks, "wires": wires });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    fs::write(tmp.path().join("in.bin"), DATA).unwrap();
    let file = tmp.path().join("in.bin");
    (tmp, file)
}

fn ahw(wf: &Path, args: &[&str]) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .args(args)
        .arg(wf)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

fn ws(wf: &Path, block: &str, job: &str) -> PathBuf {
    wf.join("workspaces").join(block).join(job)
}

fn job_events(wf: &Path, job: &str) -> String {
    fs::read_to_string(events::log_path(wf, job)).unwrap_or_default()
}

#[test]
fn t6_01_trigger_queues_a_job_and_prints_its_id() {
    let (tmp, _) = workflow(vec![source()], &[]);
    let wf = tmp.path();
    let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .args(["trigger", path(wf), "a", "--text", "x"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let job = String::from_utf8(out.stdout).unwrap().trim().to_owned();
    assert_eq!(job.len(), 26, "ULID expected, got `{job}`");
    assert_eq!(
        Queue::open(wf, "a").unwrap().jobs().unwrap(),
        std::slice::from_ref(&job)
    );
    assert!(!ws(wf, "a", &job).join("done.json").exists());
    assert!(!job_events(wf, &job).contains("started"));
}

#[test]
fn t6_02_wired_output_is_moved() {
    let (tmp, file) = workflow(
        vec![source(), sink("b", Path::new("unused"))],
        &[("a.file", "b.in")],
    );
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let job = engine.trigger("a", None, Some(&file)).unwrap();
    engine.step().unwrap();
    assert_eq!(
        fs::read(ws(wf, "b", &job).join("in/in/in.bin")).unwrap(),
        DATA
    );
    assert!(!ws(wf, "a", &job).join("out/file").exists());
    assert_eq!(Queue::open(wf, "b").unwrap().jobs().unwrap(), [job]);
}

fn tmp_dir() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn t6_03_output_wired_to_two_blocks_is_copied_to_both() {
    let (dir_b, dir_c) = (tmp_dir(), tmp_dir());
    let blocks = vec![source(), sink("b", dir_b.path()), sink("c", dir_c.path())];
    let (tmp, file) = workflow(blocks, &[("a.file", "b.in"), ("a.file", "c.in")]);
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let job = engine.trigger("a", None, Some(&file)).unwrap();
    engine.step().unwrap();
    for block in ["b", "c"] {
        assert_eq!(
            fs::read(ws(wf, block, &job).join("in/in/in.bin")).unwrap(),
            DATA
        );
    }
    engine.step().unwrap();
    assert_eq!(fs::read(dir_b.path().join("in.bin")).unwrap(), DATA);
    assert_eq!(fs::read(dir_c.path().join("in.bin")).unwrap(), DATA);
}

#[test]
fn t6_04_unwired_output_stays_in_the_producing_block() {
    let (tmp, file) = workflow(vec![source()], &[]);
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let job = engine.trigger("a", Some("hello"), Some(&file)).unwrap();
    engine.step().unwrap();
    let out = ws(wf, "a", &job).join("out");
    assert_eq!(fs::read(out.join("file/in.bin")).unwrap(), DATA);
    assert_eq!(
        fs::read_to_string(out.join("text/value.json")).unwrap(),
        "\"hello\""
    );
}

#[test]
fn t6_05_write_files_copies_bytes_exactly() {
    let dest = tmp_dir();
    let (tmp, file) = workflow(
        vec![source(), sink("b", dest.path())],
        &[("a.file", "b.in")],
    );
    let wf = tmp.path();
    let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .args(["trigger", path(wf), "a", "--file", path(&file)])
        .output()
        .unwrap();
    assert!(out.status.success());
    ahw(wf, &["step"]);
    ahw(wf, &["step"]);
    assert_eq!(fs::read(dest.path().join("in.bin")).unwrap(), DATA);
}

/// A block that passes its text input on.
fn relay() -> BlockType {
    BlockType {
        kind: "relay".to_owned(),
        inputs: vec![Port::new("text", "text")],
        outputs: vec![Port::new("text", "text")],
        config: Map::new(),
        run: Arc::new(|input| Ok(input.inputs.clone())),
    }
}

#[test]
fn t6_06_step_runs_exactly_one_job_per_block() {
    let relay_block = |id: &str| {
        json!({ "id": id, "kind": "relay",
        "inputs": [{ "name": "text", "type": "text" }],
        "outputs": [{ "name": "text", "type": "text" }] })
    };
    let blocks = vec![source(), relay_block("b"), relay_block("c")];
    let (tmp, _) = workflow(blocks, &[("a.text", "b.text"), ("b.text", "c.text")]);
    let wf = tmp.path();
    let ctx = Context::new();
    let _builtins = registry::register_builtins(&ctx).unwrap();
    let _relay = registry::register(&ctx, relay()).unwrap();
    let engine = Engine::new(wf, ctx).unwrap();

    let jobs: Vec<(&str, [String; 2])> = ["a", "b", "c"]
        .map(|b| {
            (
                b,
                [0, 1].map(|_| engine.trigger(b, Some("t"), None).unwrap()),
            )
        })
        .into();
    assert_eq!(engine.step().unwrap(), 3);

    for (block, [first, second]) in &jobs {
        let started = |job: &str| {
            job_events(wf, job)
                .lines()
                .filter(|l| l.contains("started") && l.contains(&format!("\"block\":\"{block}\"")))
                .count()
        };
        assert_eq!((started(first), started(second)), (1, 0), "block {block}");
    }
    let len = |b: &str| Queue::open(wf, b).unwrap().jobs().unwrap().len();
    assert_eq!((len("a"), len("b"), len("c")), (1, 2, 2));
}

#[test]
fn t6_07_nothing_is_deleted_after_the_job_finishes() {
    let dest = tmp_dir();
    let (tmp, file) = workflow(
        vec![source(), sink("b", dest.path())],
        &[("a.file", "b.in")],
    );
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let job = engine.trigger("a", None, Some(&file)).unwrap();
    engine.step().unwrap();
    engine.step().unwrap();
    assert!(dest.path().join("in.bin").exists());
    for block in ["a", "b"] {
        assert!(ws(wf, block, &job).join("done.json").exists(), "{block}");
    }
    assert!(events::log_path(wf, &job).exists());
    assert!(ws(wf, "b", &job).join("in/in/in.bin").exists());
}

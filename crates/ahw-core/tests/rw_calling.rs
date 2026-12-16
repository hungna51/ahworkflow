//! G11 RW-01 to RW-11, RW-18 to RW-24: `run_workflow` core behaviour, ports,
//! revision pinning, non-blocking dispatch, cross-process running, two-way event logs,
//! mid-stream/split-gather/config validation, and idempotent crash recovery.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ahw_core::catalog;
use ahw_core::context::Context;
use ahw_core::engine::calling::{CallFaultHook, DispatchRecord, FAULT_HOOK_KEY, SELF_WORKFLOW};
use ahw_core::engine::{BlockState, Engine};
use ahw_core::events::{self, EventKind};
use ahw_core::host::Host;
use ahw_core::model::{Workflow, between_split_and_gather};
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::report;
use ahw_core::store::Queue;
use serde_json::{Map, Value, json};

const AHW_BIN: &str = env!("CARGO_BIN_EXE_ahw");
const TEST_PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(12);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn write_wf(dir: &Path, val: Value) {
    fs::create_dir_all(dir).unwrap();
    fs::write(
        dir.join("workflow.json"),
        serde_json::to_vec_pretty(&val).unwrap(),
    )
    .unwrap();
}

#[test]
fn rw_01_register_builtins_keeps_g1_count_and_engine_host_register_run_workflow() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let g1_kinds = registry::kinds(&ctx);
    assert!(
        !g1_kinds.iter().any(|k| k == "run_workflow"),
        "register_builtins must keep fixed G1 count without run_workflow: {g1_kinds:?}"
    );
    assert_eq!(g1_kinds.len(), 7, "locked G1 builtins count must stay 7");

    let tmp = tempfile::tempdir().unwrap();
    let wf_dir = tmp.path().join("wfa");
    write_wf(
        &wf_dir,
        json!({
            "schema_version": 1,
            "blocks": [
                {
                    "id": "call1",
                    "kind": "run_workflow",
                    "position": {"x": 0, "y": 0},
                    "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                    "outputs": [{"name": "out", "type": "json"}],
                    "config": {"workflow": "wfb", "block": "start", "data_port": "", "files_port": "", "max_depth": 20}
                }
            ],
            "wires": []
        }),
    );

    // Both Engine::open and Host::open must recognize `run_workflow` registered in Context.
    let _eng = Engine::open(&wf_dir).expect("Engine::open accepts run_workflow");
    let host = Host::open(&wf_dir).expect("Host::open accepts run_workflow");
    host.start().expect("Host::start validates run_workflow");
    host.stop().unwrap();
}

#[test]
fn rw_02_transfers_json_object_and_copied_files_independently_to_no_input_target() {
    let tmp = tempfile::tempdir().unwrap();
    let src_dir = tmp.path().join("src_files");
    fs::create_dir_all(&src_dir).unwrap();
    fs::write(src_dir.join("one.txt"), b"first").unwrap();
    fs::write(src_dir.join("two.txt"), b"second").unwrap();

    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");

    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {
                    "id": "emit",
                    "kind": "test_emit",
                    "position": {"x": 0, "y": 0},
                    "inputs": [],
                    "outputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}]
                },
                {
                    "id": "call1",
                    "kind": "run_workflow",
                    "position": {"x": 200, "y": 0},
                    "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                    "outputs": [{"name": "out", "type": "json"}],
                    "config": {
                        "workflow": "wfb",
                        "block": "b_in",
                        "data_port": "text",
                        "files_port": "files_port",
                        "max_depth": 20
                    }
                }
            ],
            "wires": [
                {"from": "emit.data", "to": "call1.data"},
                {"from": "emit.files", "to": "call1.files"}
            ]
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {
                    "id": "b_in",
                    "kind": "b_target",
                    "position": {"x": 0, "y": 0},
                    "inputs": [],
                    "outputs": [{"name": "text", "type": "json"}, {"name": "files_port", "type": "file"}]
                }
            ],
            "wires": []
        }),
    );

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    let src_clone = src_dir.clone();
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "test_emit".into(),
                inputs: vec![],
                outputs: vec![Port::new("data", "json"), Port::new("files", "file")],
                config: Map::new(),
                run: Arc::new(move |_| {
                    let mut out = Map::new();
                    out.insert("data".into(), json!({"a": 1, "b": "x"}));
                    out.insert(
                        "files".into(),
                        Value::String(src_clone.to_string_lossy().into_owned()),
                    );
                    Ok(out)
                }),
            },
        )
        .unwrap(),
    );
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "b_target".into(),
                inputs: vec![],
                outputs: vec![Port::new("text", "json"), Port::new("files_port", "file")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::new())),
            },
        )
        .unwrap(),
    );

    let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    let caller_job = eng.trigger("emit", None, None).unwrap();
    eng.step().unwrap(); // emit
    eng.step().unwrap(); // call1

    let out_bytes = fs::read(
        wfa.join("workspaces/call1")
            .join(&caller_job)
            .join("out/out/value.json"),
    )
    .unwrap();
    let out_val: Value = serde_json::from_slice(&out_bytes).unwrap();
    let target_job = out_val["job"].as_str().unwrap().to_owned();

    let target_in = wfb.join("workspaces/b_in").join(&target_job).join("in");
    let got_json: Value =
        serde_json::from_slice(&fs::read(target_in.join("text/value.json")).unwrap()).unwrap();
    assert_eq!(got_json, json!({"a": 1, "b": "x"}));
    assert_eq!(
        fs::read(target_in.join("files_port/one.txt")).unwrap(),
        b"first"
    );
    assert_eq!(
        fs::read(target_in.join("files_port/two.txt")).unwrap(),
        b"second"
    );

    // Mutate / delete caller source files; target job's copied files must stay unchanged.
    fs::write(src_dir.join("one.txt"), b"mutated").unwrap();
    fs::remove_file(src_dir.join("two.txt")).unwrap();
    assert_eq!(
        fs::read(target_in.join("files_port/one.txt")).unwrap(),
        b"first"
    );
    assert_eq!(
        fs::read(target_in.join("files_port/two.txt")).unwrap(),
        b"second"
    );
}

#[test]
fn rw_03_ignores_target_files_per_job_each_and_creates_one_job_with_all_files() {
    let tmp = tempfile::tempdir().unwrap();
    let src_dir = tmp.path().join("src_three");
    fs::create_dir_all(&src_dir).unwrap();
    for f in ["f1.txt", "f2.txt", "f3.txt"] {
        fs::write(src_dir.join(f), f.as_bytes()).unwrap();
    }

    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_files", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "files", "type": "file"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "b_in", "data_port": "", "files_port": "file", "max_depth": 20}}
            ],
            "wires": [{"from": "emit.files", "to": "call1.files"}]
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}, {"name": "file", "type": "file"}], "config": {"files_per_job": "each"}}
            ],
            "wires": []
        }),
    );

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    let src_c = src_dir.clone();
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "emit_files".into(),
                inputs: vec![],
                outputs: vec![Port::new("files", "file")],
                config: Map::new(),
                run: Arc::new(move |_| {
                    Ok(Map::from_iter([(
                        "files".into(),
                        Value::String(src_c.to_string_lossy().into_owned()),
                    )]))
                }),
            },
        )
        .unwrap(),
    );

    let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    eng.trigger("emit", None, None).unwrap();
    eng.step().unwrap();
    eng.step().unwrap();

    let queued = Queue::open(&wfb, "b_in").unwrap().jobs().unwrap();
    assert_eq!(
        queued.len(),
        1,
        "exactly one job must be queued: {queued:?}"
    );
    let inbox_files = wfb.join("workspaces/b_in").join(&queued[0]).join("in/file");
    for f in ["f1.txt", "f2.txt", "f3.txt"] {
        assert!(inbox_files.join(f).is_file(), "missing {f}");
    }
}

#[test]
fn rw_04_unwired_data_and_files_create_empty_job_at_no_input_target() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "src", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "b_in", "data_port": "text", "files_port": "file", "max_depth": 20}}
            ],
            "wires": []
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}, {"name": "file", "type": "file"}]}
            ],
            "wires": []
        }),
    );

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    eng.trigger("call1", None, None).unwrap();
    eng.step().unwrap();

    let queued = Queue::open(&wfb, "b_in").unwrap().jobs().unwrap();
    assert_eq!(queued.len(), 1);
    let inbox = wfb.join("workspaces/b_in").join(&queued[0]).join("in");
    assert!(!inbox.join("text").exists());
    assert!(!inbox.join("file").exists());
}

#[test]
fn rw_05_text_target_port_accepts_string_and_rejects_non_string_json() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_hi", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "b_in", "data_port": "text", "files_port": "", "max_depth": 20}}
            ],
            "wires": [{"from": "emit.out", "to": "call1.data"}]
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]}
            ],
            "wires": []
        }),
    );

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "emit_hi".into(),
                inputs: vec![],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!("xin chào"))]))),
            },
        )
        .unwrap(),
    );
    let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);

    // Valid string
    eng.trigger("emit", None, None).unwrap();
    eng.step().unwrap();
    eng.step().unwrap();
    assert_eq!(Queue::open(&wfb, "b_in").unwrap().jobs().unwrap().len(), 1);

    // Non-string JSON injected directly into `call1`'s `in/data`
    let j2 = eng.trigger("call1", None, None).unwrap();
    let data_file = wfa
        .join("workspaces/call1")
        .join(&j2)
        .join("in/data/value.json");
    fs::create_dir_all(data_file.parent().unwrap()).unwrap();
    fs::write(&data_file, b"123").unwrap();
    assert!(eng.step().is_err(), "number into text port must error");
    assert_eq!(Queue::open(&wfb, "b_in").unwrap().jobs().unwrap().len(), 1);

    let _ = eng.resume("call1");
    let j3 = eng.trigger("call1", None, None).unwrap();
    let d3 = wfa
        .join("workspaces/call1")
        .join(&j3)
        .join("in/data/value.json");
    fs::create_dir_all(d3.parent().unwrap()).unwrap();
    fs::write(&d3, br#"{"x":1}"#).unwrap();
    assert!(eng.step().is_err(), "object into text port must error");
    assert_eq!(Queue::open(&wfb, "b_in").unwrap().jobs().unwrap().len(), 1);
}

#[test]
fn rw_06_renaming_target_display_name_keeps_folder_reference_working() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("folder_b");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "call1", "kind": "run_workflow", "position": {"x":0,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "folder_b", "block": "b_in", "data_port": "", "files_port": "", "max_depth": 20}}
            ],
            "wires": []
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "name": "Tên Cũ",
            "blocks": [{"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]}],
            "wires": []
        }),
    );
    catalog::rename(&wfb, "Tên Mới Đổi").unwrap();

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    eng.trigger("call1", None, None).unwrap();
    eng.step().unwrap();
    assert_eq!(Queue::open(&wfb, "b_in").unwrap().jobs().unwrap().len(), 1);
}

#[test]
fn rw_07_self_workflow_imported_to_new_folder_calls_the_imported_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let orig = tmp.path().join("wf_orig");
    let copy_root = tmp.path().join("copy_root");
    write_wf(
        &orig,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "call1", "kind": "run_workflow", "position": {"x":0,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": SELF_WORKFLOW, "block": "b_in", "data_port": "", "files_port": "", "max_depth": 20}},
                {"id": "b_in", "kind": "manual_input", "position": {"x":200,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]}
            ],
            "wires": []
        }),
    );
    let imported = catalog::import(&copy_root, &orig).unwrap();

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    let eng = Engine::new(&imported, ctx).unwrap().keeping(regs);
    eng.trigger("call1", None, None).unwrap();
    eng.step().unwrap();

    assert_eq!(
        Queue::open(&imported, "b_in")
            .unwrap()
            .jobs()
            .unwrap()
            .len(),
        1
    );
    assert!(
        Queue::open(&orig, "b_in")
            .unwrap()
            .jobs()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn rw_08_called_job_pins_target_revision_at_creation_time() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_hi", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "b_in", "data_port": "text", "files_port": "", "max_depth": 20}}
            ],
            "wires": [{"from": "emit.out", "to": "call1.data"}]
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "revision": 1,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]},
                {"id": "p", "kind": "process", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "text"}], "outputs": [{"name": "argv", "type": "json"}, {"name": "env", "type": "json"}],
                 "config": {"command": [TEST_PLUGIN, "argv", "rev1"], "timeout_s": 5}}
            ],
            "wires": [{"from": "b_in.text", "to": "p.in"}]
        }),
    );

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "emit_hi".into(),
                inputs: vec![],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!("hi"))]))),
            },
        )
        .unwrap(),
    );
    let eng_a = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    let caller_job = eng_a.trigger("emit", None, None).unwrap();
    eng_a.step().unwrap();
    eng_a.step().unwrap();
    let out: Value = serde_json::from_slice(
        &fs::read(
            wfa.join("workspaces/call1")
                .join(&caller_job)
                .join("out/out/value.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let jb = out["job"].as_str().unwrap().to_owned();

    // Save rev1 snapshot and upgrade wfb to rev2 writing marker2.
    fs::create_dir_all(wfb.join("state/revisions")).unwrap();
    fs::copy(
        wfb.join("workflow.json"),
        wfb.join("state/revisions/1.json"),
    )
    .unwrap();
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "revision": 2,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]},
                {"id": "p", "kind": "process", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "text"}], "outputs": [{"name": "argv", "type": "json"}, {"name": "env", "type": "json"}],
                 "config": {"command": [TEST_PLUGIN, "argv", "rev2"], "timeout_s": 5}}
            ],
            "wires": [{"from": "b_in.text", "to": "p.in"}]
        }),
    );

    let eng_b = Engine::open(&wfb).unwrap();
    assert_eq!(eng_b.job_revision(&jb).unwrap(), 1);
    eng_b.step().unwrap();
    eng_b.step().unwrap();
    let ran_argv = fs::read_to_string(
        wfb.join("workspaces/p")
            .join(&jb)
            .join("out/argv/value.json"),
    )
    .unwrap();
    assert!(
        ran_argv.contains("rev1"),
        "jb must run revision 1: {ran_argv}"
    );
    assert!(!ran_argv.contains("rev2"), "jb must not jump to revision 2");
}

#[test]
fn rw_09_non_blocking_out_and_independent_cancel_when_target_stopped() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "call1", "kind": "run_workflow", "position": {"x":0,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "b_in", "data_port": "", "files_port": "", "max_depth": 20}},
                {"id": "after", "kind": "process", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "in", "type": "json"}],
                 "config": {"command": [TEST_PLUGIN, "echo"], "timeout_s": 5}},
                {"id": "park", "kind": "approval", "position": {"x":400,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "approved", "type": "json"}, {"name": "rejected", "type": "json"}]}
            ],
            "wires": [{"from": "call1.out", "to": "after.in"}, {"from": "after.in", "to": "park.in"}]
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]},
                {"id": "bad", "kind": "process", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "text"}], "outputs": [{"name": "out", "type": "json"}],
                 "config": {"command": [TEST_PLUGIN, "exit", "2"], "timeout_s": 5}}
            ],
            "wires": [{"from": "b_in.text", "to": "bad.in"}]
        }),
    );

    let host_a = Host::open(&wfa).unwrap();
    host_a.start().unwrap();
    let ja = host_a.trigger("call1", None, &[]).unwrap().remove(0);
    wait_until(
        "caller continues past run_workflow while B is stopped",
        || {
            wfa.join("workspaces/after")
                .join(&ja)
                .join("done.json")
                .exists()
        },
    );
    let out: Value = serde_json::from_slice(
        &fs::read(
            wfa.join("workspaces/after")
                .join(&ja)
                .join("in/in/value.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(out["workflow"], "wfb");
    assert_eq!(out["block"], "b_in");
    let jb = out["job"].as_str().unwrap().to_owned();

    // Job at stopped B sits in queue; canceling caller does NOT cancel jb.
    host_a.cancel(&ja).unwrap();
    assert_eq!(
        Queue::open(&wfb, "b_in").unwrap().jobs().unwrap(),
        vec![jb.clone()]
    );

    // Now start B; jb runs and fails at `bad` without touching A (`call1` is not paused).
    let eng_b = Engine::open(&wfb).unwrap();
    eng_b.step().unwrap();
    let _ = eng_b.step();
    assert_eq!(eng_a_state(&wfa, "call1"), BlockState::Running);
    host_a.stop().unwrap();
}

fn eng_a_state(dir: &Path, block: &str) -> BlockState {
    let eng = Engine::open(dir).unwrap();
    eng.block_state(block).unwrap()
}

#[test]
fn rw_10_calls_live_target_under_separate_engine_lock_within_2_seconds() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_hi", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "b_in", "data_port": "text", "files_port": "", "max_depth": 20}}
            ],
            "wires": [{"from": "emit.out", "to": "call1.data"}]
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]},
                {"id": "p", "kind": "process", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "text"}], "outputs": [{"name": "in", "type": "text"}],
                 "config": {"command": [TEST_PLUGIN, "echo"], "timeout_s": 5}}
            ],
            "wires": [{"from": "b_in.text", "to": "p.in"}]
        }),
    );

    // Separate OS process `ahw run` holds B's EngineLock.
    let data_tmp = tmp.path().join("ahw_data");
    fs::create_dir_all(&data_tmp).unwrap();
    let mut child = std::process::Command::new(AHW_BIN)
        .args(["run", wfb.to_str().unwrap()])
        .env("AHW_DATA_DIR", &data_tmp)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    wait_until("ahw run acquires engine.lock", || {
        wfb.join("state/engine.lock").exists()
    });

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "emit_hi".into(),
                inputs: vec![],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!("hi"))]))),
            },
        )
        .unwrap(),
    );
    let eng_a = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    let start = Instant::now();
    eng_a.trigger("emit", None, None).unwrap();
    eng_a.step().unwrap();
    eng_a.step().unwrap();
    wait_until("running target picks up job within 2s", || {
        fs::read_dir(wfb.join("workspaces/p"))
            .map(|rd| rd.flatten().any(|e| e.path().join("done.json").exists()))
            .unwrap_or(false)
    });
    let took = start.elapsed();
    let _ = child.kill();
    let _ = child.wait();
    assert!(took <= Duration::from_secs(2), "took {took:?}");
}

#[test]
fn rw_11_two_way_logs_and_report_render_identify_caller_and_target() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "call1", "kind": "run_workflow", "position": {"x":0,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "b_in", "data_port": "", "files_port": "", "max_depth": 20}}
            ],
            "wires": []
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]}
            ],
            "wires": []
        }),
    );

    let eng_a = Engine::open(&wfa).unwrap();
    let ja = eng_a.trigger("call1", None, None).unwrap();
    eng_a.step().unwrap();
    let out: Value = serde_json::from_slice(
        &fs::read(
            wfa.join("workspaces/call1")
                .join(&ja)
                .join("out/out/value.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let jb = out["job"].as_str().unwrap().to_owned();

    let rep_a = report::render(&wfa, &ja).unwrap();
    assert!(
        rep_a.contains("wfb") && rep_a.contains("b_in") && rep_a.contains(&jb),
        "caller report must name target workflow, block and job: {rep_a}"
    );
    let rep_b = report::render(&wfb, &jb).unwrap();
    assert!(
        rep_b.contains("wfa") && rep_b.contains("call1") && rep_b.contains(&ja),
        "target report must name caller workflow, block and job: {rep_b}"
    );

    let evs_a = events::read(&wfa, &ja).unwrap();
    assert!(evs_a.iter().any(|e| matches!(
        &e.kind,
        EventKind::CalledWorkflow { target_workflow, target_block, target_job }
        if target_workflow == "wfb" && target_block == "b_in" && target_job == &jb
    )));
    let evs_b = events::read(&wfb, &jb).unwrap();
    assert!(evs_b.iter().any(|e| matches!(
        &e.kind,
        EventKind::CalledBy { caller_workflow, caller_block, caller_job }
        if caller_workflow == "wfa" && caller_block == "call1" && caller_job == &ja
    )));
}

#[test]
fn rw_18_config_errors_pause_caller_without_target_job_and_resume_succeeds_after_fix() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]}
            ],
            "wires": []
        }),
    );

    // Try multiple invalid configurations cleanly: empty target, missing wf, bad wf json, missing block, missing port, wrong-group block (changed from 0-input to having input).
    let bad_configs = [
        json!({"workflow": "", "block": "", "data_port": "", "files_port": "", "max_depth": 20}),
        json!({"workflow": "no_such_wf", "block": "b_in", "data_port": "", "files_port": "", "max_depth": 20}),
        json!({"workflow": "wfb", "block": "missing_block", "data_port": "", "files_port": "", "max_depth": 20}),
        json!({"workflow": "wfb", "block": "b_in", "data_port": "no_such_port", "files_port": "", "max_depth": 20}),
        json!({"workflow": "wfb", "block": "b_in", "data_port": "text", "files_port": "text", "max_depth": 20}),
    ];
    for cfg in bad_configs {
        write_wf(
            &wfa,
            json!({
                "schema_version": 1,
                "blocks": [
                    {"id": "call1", "kind": "run_workflow", "position": {"x":0,"y":0},
                     "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                     "outputs": [{"name": "out", "type": "json"}],
                     "config": cfg}
                ],
                "wires": []
            }),
        );
        let eng = Engine::open(&wfa).unwrap();
        let j = eng.trigger("call1", None, None).unwrap();
        assert!(eng.step().is_err(), "bad config {cfg} must fail");
        assert!(
            Queue::open(&wfb, "b_in")
                .unwrap()
                .jobs()
                .unwrap()
                .is_empty()
        );
        eng.cancel(&j).unwrap();
        eng.resume("call1").unwrap();
    }

    // Also test corrupt target workflow.json
    let broken_wf = tmp.path().join("broken_wf");
    fs::create_dir_all(&broken_wf).unwrap();
    fs::write(broken_wf.join("workflow.json"), "{ invalid json").unwrap();
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "call1", "kind": "run_workflow", "position": {"x":0,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "broken_wf", "block": "b_in", "data_port": "", "files_port": "", "max_depth": 20}}
            ],
            "wires": []
        }),
    );
    let eng = Engine::open(&wfa).unwrap();
    let paused_job = eng.trigger("call1", None, None).unwrap();
    assert!(eng.step().is_err());

    // Fix caller config to point to valid wfb -> resume -> succeeds and creates job in wfb!
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "call1", "kind": "run_workflow", "position": {"x":0,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "b_in", "data_port": "", "files_port": "", "max_depth": 20}}
            ],
            "wires": []
        }),
    );
    let eng = Engine::open(&wfa).unwrap();
    eng.resume("call1").unwrap();
    eng.step().unwrap();
    assert!(
        wfa.join("workspaces/call1")
            .join(&paused_job)
            .join("done.json")
            .exists()
            && Queue::open(&wfb, "b_in").unwrap().jobs().unwrap().len() == 1
    );
}

#[test]
fn rw_19_calls_midstream_or_terminal_block_directly_skipping_upstream() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_hi", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "mid", "data_port": "in", "files_port": "", "max_depth": 20}}
            ],
            "wires": [{"from": "emit.out", "to": "call1.data"}]
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "upstream", "kind": "process", "position": {"x":0,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "in", "type": "json"}],
                 "config": {"command": [TEST_PLUGIN, "echo"], "timeout_s": 5}},
                {"id": "mid", "kind": "process", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "in", "type": "json"}],
                 "config": {"command": [TEST_PLUGIN, "echo"], "timeout_s": 5}},
                {"id": "end", "kind": "process", "position": {"x":400,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "in", "type": "json"}],
                 "config": {"command": [TEST_PLUGIN, "echo"], "timeout_s": 5}}
            ],
            "wires": [{"from": "upstream.in", "to": "mid.in"}, {"from": "mid.in", "to": "end.in"}]
        }),
    );

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "emit_hi".into(),
                inputs: vec![],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!({"v": "hello"}))]))),
            },
        )
        .unwrap(),
    );
    let eng_a = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    eng_a.trigger("emit", None, None).unwrap();
    eng_a.step().unwrap();
    eng_a.step().unwrap();

    let eng_b = Engine::open(&wfb).unwrap();
    assert!(
        Queue::open(&wfb, "upstream")
            .unwrap()
            .jobs()
            .unwrap()
            .is_empty()
    );
    eng_b.step().unwrap(); // mid
    eng_b.step().unwrap(); // end
    assert!(
        !wfb.join("workspaces/upstream").exists(),
        "upstream must never run"
    );
    assert!(
        fs::read_dir(wfb.join("workspaces/end"))
            .map(|rd| rd.flatten().any(|e| e.path().join("done.json").exists()))
            .unwrap_or(false),
        "downstream after mid must run to completion"
    );
}

#[test]
fn rw_20_target_with_inputs_requires_every_input_port_non_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "m", "kind": "merge", "position": {"x":0,"y":0}, "inputs": [{"name": "a", "type": "json"}, {"name": "b", "type": "json"}], "outputs": [{"name": "out", "type": "json"}], "config": {"mode": "branch"}},
                {"id": "wf_out", "kind": "write_files", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "file"}], "outputs": [], "config": {"dir": tmp.path().join("out").to_string_lossy()}}
            ],
            "wires": []
        }),
    );

    // Calling merge(a, b) lacks port b (caller only has one `data` port).
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_hi", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                {"id": "call_m", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "m", "data_port": "a", "files_port": "", "max_depth": 20}},
                {"id": "call_f", "kind": "run_workflow", "position": {"x":200,"y":200},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "wf_out", "data_port": "", "files_port": "in", "max_depth": 20}}
            ],
            "wires": [{"from": "emit.out", "to": "call_m.data"}]
        }),
    );

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "emit_hi".into(),
                inputs: vec![],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!("hi"))]))),
            },
        )
        .unwrap(),
    );
    let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    eng.trigger("emit", None, None).unwrap();
    eng.step().unwrap();
    let err_m = eng.step().unwrap_err().to_string();
    assert!(
        err_m.contains('b'),
        "expected missing port name `b`: {err_m}"
    );
    assert!(Queue::open(&wfb, "m").unwrap().jobs().unwrap().is_empty());

    // Calling write_files(in) with empty files folder fails naming `in`.
    let j = eng.trigger("call_f", None, None).unwrap();
    let empty_files = wfa.join("workspaces/call_f").join(&j).join("in/files");
    fs::create_dir_all(&empty_files).unwrap();
    let err_f = eng.step().unwrap_err().to_string();
    assert!(err_f.contains("in"), "expected missing port `in`: {err_f}");
    assert!(
        Queue::open(&wfb, "wf_out")
            .unwrap()
            .jobs()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn rw_21_refuses_gather_merge_or_block_between_split_and_gather() {
    let tmp = tempfile::tempdir().unwrap();
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "s", "kind": "split", "position": {"x":0,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "item", "type": "json"}]},
                {"id": "mid", "kind": "process", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "out", "type": "json"}], "config": {"command": [TEST_PLUGIN, "echo"], "timeout_s": 5}},
                {"id": "g", "kind": "merge", "position": {"x":400,"y":0}, "inputs": [{"name": "a", "type": "json"}], "outputs": [{"name": "out", "type": "json"}], "config": {"mode": "gather"}}
            ],
            "wires": [{"from": "s.item", "to": "mid.in"}, {"from": "mid.out", "to": "g.a"}]
        }),
    );
    let wf_b = Workflow::load(&wfb).unwrap();
    assert!(between_split_and_gather(&wf_b, "mid").is_some());
    assert!(between_split_and_gather(&wf_b, "g").is_some());
    assert!(between_split_and_gather(&wf_b, "s").is_none());

    for target in ["mid", "g"] {
        let wfa = tmp.path().join(format!("wfa_{target}"));
        write_wf(
            &wfa,
            json!({
                "schema_version": 1,
                "blocks": [
                    {"id": "emit", "kind": "emit_hi", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                    {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                     "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                     "outputs": [{"name": "out", "type": "json"}],
                     "config": {"workflow": "wfb", "block": target, "data_port": if target == "mid" { "in" } else { "a" }, "files_port": "", "max_depth": 20}}
                ],
                "wires": [{"from": "emit.out", "to": "call1.data"}]
            }),
        );
        let ctx = Context::new();
        let mut regs = registry::register_builtins(&ctx).unwrap();
        regs.push(registry::register_run_workflow(&ctx).unwrap());
        regs.push(
            registry::register(
                &ctx,
                BlockType {
                    kind: "emit_hi".into(),
                    inputs: vec![],
                    outputs: vec![Port::new("out", "json")],
                    config: Map::new(),
                    run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!("hi"))]))),
                },
            )
            .unwrap(),
        );
        let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);
        eng.trigger("emit", None, None).unwrap();
        eng.step().unwrap();
        assert!(
            eng.step().is_err(),
            "calling {target} between split and gather must fail"
        );
        assert!(
            Queue::open(&wfb, target)
                .unwrap()
                .jobs()
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn rw_22_job_entering_downstream_of_source_does_not_count_toward_source_limits() {
    let tmp = tempfile::tempdir().unwrap();
    let plugin_dir = tmp.path().join("plugins/p");
    fs::create_dir_all(&plugin_dir).unwrap();
    fs::write(
        plugin_dir.join("plugin.toml"),
        format!(
            r#"[plugin]
id = "p"
name = "P"
version = "0.1.0"
[limits]
max_running = 1
[[block]]
kind = "p-src"
source = true
outputs = [{{ name = "don", type = "json" }}]
[[block]]
kind = "p-work"
command = ['{TEST_PLUGIN}', 'sleep', '1']
inputs = [{{ name = "in", type = "json" }}]
outputs = [{{ name = "out", "type" = "json" }}]
"#
        ),
    )
    .unwrap();

    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_hi", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "work", "data_port": "in", "files_port": "", "max_depth": 20}}
            ],
            "wires": [{"from": "emit.out", "to": "call1.data"}]
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "src", "kind": "p-src", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "don", "type": "json"}], "config": {"max_in_flight": 1}},
                {"id": "work", "kind": "p-work", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "out", "type": "json"}]}
            ],
            "wires": [{"from": "src.don", "to": "work.in"}]
        }),
    );

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "emit_hi".into(),
                inputs: vec![],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!("hello"))]))),
            },
        )
        .unwrap(),
    );
    // Register p-src and p-work types directly to test `origin.json` omission cleanly.
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "p-src".into(),
                inputs: vec![],
                outputs: vec![Port::new("don", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::new())),
            },
        )
        .unwrap(),
    );
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "p-work".into(),
                inputs: vec![Port::new("in", "json")],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::new())),
            },
        )
        .unwrap(),
    );

    let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    eng.trigger("emit", None, None).unwrap();
    eng.step().unwrap(); // emit
    eng.step().unwrap(); // call1
    let mut out_files = fs::read_dir(wfa.join("workspaces/call1")).unwrap();
    let call_dir = out_files.next().unwrap().unwrap().path();
    let out: Value =
        serde_json::from_slice(&fs::read(call_dir.join("out/out/value.json")).unwrap()).unwrap();
    let jb = out["job"].as_str().unwrap();
    assert!(
        !wfb.join("runs").join(jb).join("origin.json").exists(),
        "job entering non-source block downstream of source must have no origin.json"
    );
}

#[test]
fn rw_23_idempotent_dispatch_no_partial_or_duplicate_jobs_on_crash() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfa,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "call1", "kind": "run_workflow", "position": {"x":0,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "b_in", "data_port": "", "files_port": "", "max_depth": 20}}
            ],
            "wires": []
        }),
    );
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "b_in", "kind": "manual_input", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "text"}]}
            ],
            "wires": []
        }),
    );

    let fail_stage = Arc::new(Mutex::new(Some("before_enqueue")));
    let hook: CallFaultHook = {
        let stage = Arc::clone(&fail_stage);
        Arc::new(move |at: &str| {
            if stage.lock().unwrap().as_deref() == Some(at) {
                return Err(format!("simulated crash at {at}"));
            }
            Ok(())
        })
    };

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    let _hook_reg = ctx.provide_new(FAULT_HOOK_KEY, hook);
    let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);

    // 1. Crash during preparation before enqueue -> queue at B has 0 jobs.
    let j = eng.trigger("call1", None, None).unwrap();
    assert!(eng.step().is_err());
    assert!(
        Queue::open(&wfb, "b_in")
            .unwrap()
            .jobs()
            .unwrap()
            .is_empty()
    );

    // 2. Retry until just after `dispatch.json` has `dispatched: true`, before `done.json` writes.
    *fail_stage.lock().unwrap() = Some("after_dispatch");
    eng.resume("call1").unwrap();
    assert!(eng.step().is_err());
    let q_once = Queue::open(&wfb, "b_in").unwrap().jobs().unwrap();
    assert_eq!(q_once.len(), 1);
    let rec: DispatchRecord = serde_json::from_slice(
        &fs::read(wfa.join("workspaces/call1").join(&j).join("dispatch.json")).unwrap(),
    )
    .unwrap();
    assert!(rec.dispatched);

    // 3. Re-running after crash returns the same `out` and creates NO second job!
    *fail_stage.lock().unwrap() = None;
    eng.resume("call1").unwrap();
    eng.step().unwrap();
    let q_after = Queue::open(&wfb, "b_in").unwrap().jobs().unwrap();
    assert_eq!(q_after, q_once, "must never enqueue a second job on replay");
    let out: Value = serde_json::from_slice(
        &fs::read(
            wfa.join("workspaces/call1")
                .join(&j)
                .join("out/out/value.json"),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(out["job"], rec.target_job);
}

#[test]
fn rw_24_ahw_trigger_midstream_keeps_old_behavior_and_core_has_no_domain_words() {
    let tmp = tempfile::tempdir().unwrap();
    let wfb = tmp.path().join("wfb");
    write_wf(
        &wfb,
        json!({
            "schema_version": 1,
            "blocks": [
                {"id": "s", "kind": "split", "position": {"x":0,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "item", "type": "json"}]},
                {"id": "mid", "kind": "process", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "out", "type": "json"}], "config": {"command": [TEST_PLUGIN, "echo"]}},
                {"id": "g", "kind": "merge", "position": {"x":400,"y":0}, "inputs": [{"name": "a", "type": "json"}], "outputs": [{"name": "out", "type": "json"}], "config": {"mode": "gather"}}
            ],
            "wires": [{"from": "s.item", "to": "mid.in"}, {"from": "mid.out", "to": "g.a"}]
        }),
    );

    // `ahw trigger` keeps pre-G11 behaviour (does not check input completeness or split-gather).
    let out = std::process::Command::new(AHW_BIN)
        .args(["trigger", wfb.to_str().unwrap(), "mid", "--text", "hi"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "ahw trigger on midstream block must remain allowed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    // Calling implementation in `engine/calling.rs` has zero domain-specific words ("teams", "đơn").
    let src = include_str!("../src/engine/calling.rs").to_lowercase();
    assert!(!src.contains("teams") && !src.contains("đơn"));
}

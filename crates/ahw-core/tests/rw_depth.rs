//! G11 RW-16 and RW-17: self-calling workflows through a source block with `max_in_flight = 1`,
//! `call_depth` propagation (including `split` children), and `max_depth` enforcement.

use std::fs;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::engine::calling::read_call_depth;
use ahw_core::host::Host;
use ahw_core::model::Workflow;
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::secrets::{self, MemStore};
use ahw_core::store::Queue;
use serde_json::{Map, json};

const TEST_PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(12);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn rw_16_self_call_into_own_source_with_max_in_flight_1_and_stop_condition_completes() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let p_dir = data.join("plugins/p");
    let wf = data.join("workflows/x");
    fs::create_dir_all(&p_dir).unwrap();
    fs::create_dir_all(&wf).unwrap();

    fs::write(
        p_dir.join("script.jsonl"),
        format!(
            "{}\n{}\n{}\n",
            json!({"expect": "ready"}),
            json!({"send": {"job": {"block": "src", "key": "k0", "outputs": {"n": "go"}}}}),
            json!({"expect": "ack"}),
        ),
    )
    .unwrap();
    fs::write(
        p_dir.join("plugin.toml"),
        format!(
            r#"[plugin]
id = "p"
name = "P"
version = "0.1.0"
[listen]
command = ['{TEST_PLUGIN}', 'listen', 'script.jsonl']
[[block]]
kind = "p-src"
source = true
outputs = [{{ name = "n", type = "json" }}]
"#
        ),
    )
    .unwrap();

    fs::write(
        wf.join("workflow.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "blocks": [
                {"id": "src", "kind": "p-src", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "n", "type": "json"}], "config": {"max_in_flight": 1}},
                {"id": "cond", "kind": "if", "position": {"x":150,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "true", "type": "json"}, {"name": "false", "type": "json"}], "config": {"expr": "data == 'go'"}},
                {"id": "make_stop", "kind": "process", "position": {"x":250,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "argv", "type": "json"}, {"name": "env", "type": "json"}],
                 "config": {"command": [TEST_PLUGIN, "argv", "stop"], "timeout_s": 5}},
                {"id": "self_call", "kind": "run_workflow", "position": {"x":400,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "__self__", "block": "src", "data_port": "n", "files_port": "", "max_depth": 20}},
                {"id": "done_proc", "kind": "process", "position": {"x":300,"y":150}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "in", "type": "json"}],
                 "config": {"command": [TEST_PLUGIN, "echo"], "timeout_s": 5}}
            ],
            "wires": [
                {"from": "src.n", "to": "cond.in"},
                {"from": "cond.true", "to": "make_stop.in"},
                {"from": "make_stop.argv", "to": "self_call.data"},
                {"from": "cond.false", "to": "done_proc.in"}
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    // Note: Workflow::validate accepts self-call (not a wire cycle).
    let parsed = Workflow::load(&wf).unwrap();
    assert!(parsed.validate(&Default::default()).is_ok());

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    let secrets = Arc::new(MemStore::default());
    regs.push(secrets::provide(&ctx, secrets));
    let loaded = ahw_core::plugin::load_dir(&ctx, &data.join("plugins")).unwrap();
    regs.extend(loaded);

    let host = Host::new(&wf, ctx);
    host.start().unwrap();
    wait_until("self_call finishes iteration 1 and queues job 2", || {
        fs::read_dir(wf.join("workspaces/self_call"))
            .map(|rd| rd.flatten().any(|e| e.path().join("done.json").exists()))
            .unwrap_or(false)
    });
    wait_until(
        "iteration 2 hits stop branch at done_proc without deadlock",
        || {
            fs::read_dir(wf.join("workspaces/done_proc"))
                .map(|rd| rd.flatten().any(|e| e.path().join("done.json").exists()))
                .unwrap_or(false)
        },
    );
    assert!(
        wf.join("workspaces/self_call")
            .read_dir()
            .unwrap()
            .flatten()
            .any(|e| e.path().join("done.json").exists()),
        "first job completed self_call without deadlock"
    );
    host.stop().unwrap();
}

#[test]
fn rw_17_call_depth_increments_survives_split_and_stops_at_max_depth() {
    let tmp = tempfile::tempdir().unwrap();
    let wfa = tmp.path().join("wfa");
    let wfb = tmp.path().join("wfb");
    fs::create_dir_all(&wfa).unwrap();
    fs::create_dir_all(&wfb).unwrap();

    fs::write(
        wfa.join("workflow.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_arr", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "step1", "data_port": "text", "files_port": "", "max_depth": 2}}
            ],
            "wires": [{"from": "emit.out", "to": "call1.data"}]
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        wfb.join("workflow.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "blocks": [
                {"id": "step1", "kind": "step_json", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "text", "type": "json"}]},
                {"id": "sp", "kind": "split", "position": {"x":150,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "item", "type": "json"}]},
                {"id": "call2", "kind": "run_workflow", "position": {"x":300,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "step1", "data_port": "text", "files_port": "", "max_depth": 2}}
            ],
            "wires": [{"from": "step1.text", "to": "sp.in"}, {"from": "sp.item", "to": "call2.data"}]
        }))
        .unwrap(),
    )
    .unwrap();

    let register_helpers = |c: &Context, r: &mut Vec<ahw_core::context::Registration>| {
        r.push(
            registry::register(
                c,
                BlockType {
                    kind: "emit_arr".into(),
                    inputs: vec![],
                    outputs: vec![Port::new("out", "json")],
                    config: Map::new(),
                    run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!(r#"["x"]"#))]))),
                },
            )
            .unwrap(),
        );
        r.push(
            registry::register(
                c,
                BlockType {
                    kind: "step_json".into(),
                    inputs: vec![],
                    outputs: vec![Port::new("text", "json")],
                    config: Map::new(),
                    run: Arc::new(|input| Ok(input.inputs.clone())),
                },
            )
            .unwrap(),
        );
    };

    let ctx_a = Context::new();
    let mut regs_a = registry::register_builtins(&ctx_a).unwrap();
    regs_a.push(registry::register_run_workflow(&ctx_a).unwrap());
    register_helpers(&ctx_a, &mut regs_a);

    let eng_a = Engine::new(&wfa, ctx_a).unwrap().keeping(regs_a);
    let root = eng_a.trigger("emit", None, None).unwrap();
    assert_eq!(read_call_depth(&wfa, &root), 0);
    eng_a.step().unwrap(); // emit
    eng_a.step().unwrap(); // call1 (depth 0 -> creates jb1 at depth 1)

    let jb1 = Queue::open(&wfb, "step1")
        .unwrap()
        .jobs()
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(read_call_depth(&wfb, &jb1), 1);

    let ctx_b = Context::new();
    let mut regs_b = registry::register_builtins(&ctx_b).unwrap();
    regs_b.push(registry::register_run_workflow(&ctx_b).unwrap());
    register_helpers(&ctx_b, &mut regs_b);
    let eng_b = Engine::new(&wfb, ctx_b).unwrap().keeping(regs_b);
    eng_b.step().unwrap(); // step1
    eng_b.step().unwrap(); // sp -> child `<jb1>.1` keeps depth 1
    let child = format!("{jb1}.1");
    assert_eq!(
        read_call_depth(&wfb, &child),
        1,
        "split child must inherit call_depth = 1"
    );

    eng_b.step().unwrap(); // call2 (depth 1 -> creates jb2 at depth 2)
    let jb2 = Queue::open(&wfb, "step1")
        .unwrap()
        .jobs()
        .unwrap()
        .pop()
        .unwrap();
    assert_eq!(read_call_depth(&wfb, &jb2), 2);

    // Manually seed split input for `jb2`? No, trigger `call2` directly on a depth-2 job and hit max_depth == 2!
    let j_stop = jb2;
    let stop_in = wfb.join("workspaces/call2").join(&j_stop).join("in/data");
    fs::create_dir_all(&stop_in).unwrap();
    fs::write(stop_in.join("value.json"), br#""[\"x\"]""#).unwrap();
    Queue::open(&wfb, "call2")
        .unwrap()
        .push(&j_stop, b"{}")
        .unwrap();
    let err = eng_b.step().unwrap_err().to_string();
    assert!(err.contains('2'), "expected max_depth 2 in error: {err}");
    assert!(
        Queue::open(&wfb, "step1")
            .unwrap()
            .jobs()
            .unwrap()
            .is_empty()
    );
}

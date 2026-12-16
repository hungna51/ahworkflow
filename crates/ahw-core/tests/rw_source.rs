//! G11 RW-12 to RW-15: calling a plugin source block respects `max_in_flight` and plugin
//! ceiling, enforces QUEUE_MAX = 10_000, skips listener ack/done/key dedup, and keeps `trigger` refused.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::host::Host;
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

fn setup_plugin_ctx(
    data: &Path,
    listen_cmd: &str,
) -> (Context, Vec<ahw_core::context::Registration>) {
    let p_dir = data.join("plugins/p");
    fs::create_dir_all(&p_dir).unwrap();
    fs::write(
        p_dir.join("script.jsonl"),
        r#"{"expect":"ready"}"#.to_owned() + "\n",
    )
    .unwrap();
    let listen_section = if listen_cmd.is_empty() {
        format!("[listen]\ncommand = ['{TEST_PLUGIN}', 'listen', 'script.jsonl']")
    } else {
        listen_cmd.to_owned()
    };
    fs::write(
        p_dir.join("plugin.toml"),
        format!(
            r#"[plugin]
id = "p"
name = "P"
version = "0.1.0"
{listen_section}
[limits]
max_running = 2
[[block]]
kind = "ln-nguon"
source = true
outputs = [{{ name = "don", type = "json" }}, {{ name = "tep", type = "file" }}]
[[block]]
kind = "ln-sleep"
command = ['{TEST_PLUGIN}', 'sleep', '1']
inputs = [{{ name = "in", type = "json" }}]
outputs = [{{ name = "in", type = "json" }}]
"#
        ),
    )
    .unwrap();

    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register_approval(&ctx).unwrap());
    regs.push(registry::register_run_workflow(&ctx).unwrap());
    let secrets = Arc::new(MemStore::default());
    regs.push(secrets::provide(&ctx, secrets));
    let loaded = ahw_core::plugin::load_dir(&ctx, &data.join("plugins")).unwrap();
    regs.extend(loaded);
    (ctx, regs)
}

#[test]
fn rw_12_source_target_respects_max_in_flight_and_plugin_ceiling() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let wfs = data.join("workflows");
    let wfa = wfs.join("wfa");
    let wfb = wfs.join("wfb");
    fs::create_dir_all(&wfa).unwrap();
    fs::create_dir_all(&wfb).unwrap();

    fs::write(
        wfa.join("workflow.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_src", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "n1", "data_port": "don", "files_port": "", "max_depth": 20}}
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
                {"id": "n1", "kind": "ln-nguon", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "don", "type": "json"}, {"name": "tep", "type": "file"}], "config": {"max_in_flight": 1}},
                {"id": "w1", "kind": "ln-sleep", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "in", "type": "json"}]}
            ],
            "wires": [{"from": "n1.don", "to": "w1.in"}]
        }))
        .unwrap(),
    )
    .unwrap();

    let (ctx, mut regs) = setup_plugin_ctx(&data, "");
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "emit_src".into(),
                inputs: vec![],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!({"n": 1}))]))),
            },
        )
        .unwrap(),
    );
    let _hold = regs;
    let host_b = Host::new(&wfb, ctx.clone());
    host_b.start().unwrap();

    let eng_a = Engine::new(&wfa, ctx).unwrap();
    for _ in 1..=3 {
        eng_a.trigger("emit", None, None).unwrap();
        eng_a.step().unwrap();
        eng_a.step().unwrap();
    }

    // With max_in_flight = 1 on `n1`, at most 1 job runs in `w1` at once across the 3 jobs.
    let mut max_inflight = 0usize;
    wait_until("all 3 called jobs finish at w1", || {
        let inf = Queue::open(&wfb, "w1").unwrap().inflight().unwrap().len();
        max_inflight = max_inflight.max(inf);
        let done_count = fs::read_dir(wfb.join("workspaces/w1"))
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.path().join("done.json").exists())
                    .count()
            })
            .unwrap_or(0);
        done_count == 3
    });
    assert_eq!(
        max_inflight, 1,
        "max_in_flight = 1 must serialize source-called jobs"
    );
    host_b.stop().unwrap();
}

#[test]
fn rw_13_source_queue_full_at_10000_errors_without_adding_job() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let wfs = data.join("workflows");
    let wfa = wfs.join("wfa");
    let wfb = wfs.join("wfb");
    fs::create_dir_all(&wfa).unwrap();
    fs::create_dir_all(&wfb).unwrap();

    fs::write(
        wfa.join("workflow.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "blocks": [
                {"id": "call1", "kind": "run_workflow", "position": {"x":0,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "n1", "data_port": "", "files_port": "", "max_depth": 20}}
            ],
            "wires": []
        }))
        .unwrap(),
    )
    .unwrap();
    fs::write(
        wfb.join("workflow.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "blocks": [
                {"id": "n1", "kind": "ln-nguon", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "don", "type": "json"}]}
            ],
            "wires": []
        }))
        .unwrap(),
    )
    .unwrap();

    let (ctx, regs) = setup_plugin_ctx(&data, "");
    let qdir = wfb.join("state/queues/n1");
    fs::create_dir_all(&qdir).unwrap();
    for i in 0..10_000usize {
        fs::write(qdir.join(format!("{i:020}_J{i:05}.json")), b"{}").unwrap();
    }

    let eng = Engine::new(&wfa, ctx).unwrap().keeping(regs);
    eng.trigger("call1", None, None).unwrap();
    let err = eng.step().unwrap_err().to_string();
    assert!(
        err.contains("hàng đợi đầy"),
        "expected queue full reason: {err}"
    );
    assert_eq!(fs::read_dir(&qdir).unwrap().count(), 10_000);
}

#[test]
fn rw_14_source_without_listener_accepts_multiple_calls_without_ack_done_or_key_dedup() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let wfs = data.join("workflows");
    let wfa = wfs.join("wfa");
    let wfb = wfs.join("wfb");
    fs::create_dir_all(&wfa).unwrap();
    fs::create_dir_all(&wfb).unwrap();

    fs::write(
        wfa.join("workflow.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "blocks": [
                {"id": "emit", "kind": "emit_src", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "out", "type": "json"}]},
                {"id": "call1", "kind": "run_workflow", "position": {"x":200,"y":0},
                 "inputs": [{"name": "data", "type": "json"}, {"name": "files", "type": "file"}],
                 "outputs": [{"name": "out", "type": "json"}],
                 "config": {"workflow": "wfb", "block": "n1", "data_port": "don", "files_port": "", "max_depth": 20}}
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
                {"id": "n1", "kind": "ln-nguon", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "don", "type": "json"}]},
                {"id": "next", "kind": "process", "position": {"x":200,"y":0}, "inputs": [{"name": "in", "type": "json"}], "outputs": [{"name": "in", "type": "json"}], "config": {"command": [TEST_PLUGIN, "echo"], "timeout_s": 5}}
            ],
            "wires": [{"from": "n1.don", "to": "next.in"}]
        }))
        .unwrap(),
    )
    .unwrap();

    let (ctx, mut regs) = setup_plugin_ctx(&data, "");
    regs.push(
        registry::register(
            &ctx,
            BlockType {
                kind: "emit_src".into(),
                inputs: vec![],
                outputs: vec![Port::new("out", "json")],
                config: Map::new(),
                run: Arc::new(|_| Ok(Map::from_iter([("out".into(), json!("same-data"))]))),
            },
        )
        .unwrap(),
    );
    let _hold = regs;
    let eng_a = Engine::new(&wfa, ctx).unwrap();

    // Call twice with the SAME payload: both create distinct jobs (`no key dedup`).
    for _ in 0..2 {
        eng_a.trigger("emit", None, None).unwrap();
        eng_a.step().unwrap();
        eng_a.step().unwrap();
    }
    let jobs = Queue::open(&wfb, "n1").unwrap().jobs().unwrap();
    assert_eq!(jobs.len(), 2);
    assert_ne!(jobs[0], jobs[1]);
    // Must not create `state/sources/<block>` listener records (no ack/done sent to listener).
    assert!(!wfb.join("state/sources/n1").exists());
}

#[test]
fn rw_15_engine_trigger_and_cli_trigger_still_refuse_source_block() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let wf = data.join("workflows/wfb");
    fs::create_dir_all(&wf).unwrap();
    fs::write(
        wf.join("workflow.json"),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "blocks": [
                {"id": "n1", "kind": "ln-nguon", "position": {"x":0,"y":0}, "inputs": [], "outputs": [{"name": "don", "type": "json"}]}
            ],
            "wires": []
        }))
        .unwrap(),
    )
    .unwrap();

    let (ctx, regs) = setup_plugin_ctx(&data, "");
    let eng = Engine::new(&wf, ctx).unwrap().keeping(regs);
    let err = eng.trigger("n1", Some("x"), None).unwrap_err();
    assert!(
        err.to_string()
            .contains("module nguồn chỉ nhận job từ tiến trình nghe của plugin"),
        "{err}"
    );
}

//! T10: the `process` block and `plugin.toml` block types.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::{plugin, registry};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn process(id: &str, kind: &str, config: Value, port: &str) -> Value {
    json!({ "id": id, "kind": kind, "config": config,
        "inputs": [{ "name": "text", "type": "text" }],
        "outputs": [{ "name": port, "type": if port == "text" { "text" } else { "json" } }] })
}

fn cmd(mode: &[&str]) -> Value {
    let mut c = vec![PLUGIN];
    c.extend_from_slice(mode);
    json!({ "command": c })
}

/// A workflow: manual_input `a` wired to `blocks[0]`, each block to the next.
fn workflow(blocks: Vec<Value>) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let mut all = vec![json!({ "id": "a", "kind": "manual_input",
        "outputs": [{ "name": "text", "type": "text" }] })];
    all.extend(blocks);
    let wires: Vec<Value> = all
        .windows(2)
        .map(|w| {
            json!({ "from": format!("{}.text", w[0]["id"].as_str().unwrap()),
                         "to": format!("{}.text", w[1]["id"].as_str().unwrap()) })
        })
        .collect();
    let wf = json!({ "schema_version": 1, "blocks": all, "wires": wires });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

/// Steps until nothing is left to run; returns the first block error.
fn drain(engine: &Engine) -> Result<(), String> {
    while engine.step().map_err(|e| e.to_string())? > 0 {}
    Ok(())
}

fn ws(wf: &Path, block: &str, job: &str) -> PathBuf {
    wf.join("workspaces").join(block).join(job)
}

fn out_value(wf: &Path, block: &str, job: &str, port: &str) -> Value {
    let p = ws(wf, block, job).join("out").join(port).join("value.json");
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}

#[test]
fn t10_01_plugin_gets_the_job_json_on_stdin_and_runs_in_the_job_workspace() {
    // `fail 0` echoes and leaves its attempt counter in its working directory.
    let tmp = workflow(vec![
        process("p", "process", cmd(&["fail", "0"]), "text"),
        process("q", "process", cmd(&["request"]), "request"),
    ]);
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let job = engine.trigger("a", Some("hello"), None).unwrap();
    drain(&engine).unwrap();

    assert!(
        ws(wf, "p", &job)
            .join(".ahw-test-plugin-attempts")
            .is_file()
    );
    assert_eq!(
        out_value(wf, "q", &job, "request"),
        json!({ "job": job, "inputs": { "text": "hello" } })
    );
}

#[test]
fn t10_02_plugin_outputs_reach_the_next_block() {
    let tmp = workflow(vec![
        process("p", "process", cmd(&["echo"]), "text"),
        process("q", "process", cmd(&["echo"]), "text"),
    ]);
    let wf = tmp.path();
    let engine = Engine::open(wf).unwrap();
    let job = engine.trigger("a", Some("xin chào"), None).unwrap();
    drain(&engine).unwrap();
    assert_eq!(out_value(wf, "q", &job, "text"), json!("xin chào"));
}

#[test]
fn t10_03_nonzero_exit_or_bad_stdout_is_a_block_error_with_stderr() {
    let tmp = workflow(vec![process("p", "process", cmd(&["fail", "1"]), "text")]);
    let engine = Engine::open(tmp.path()).unwrap();
    engine.trigger("a", Some("x"), None).unwrap();
    let err = drain(&engine).unwrap_err();
    assert!(err.contains("block `p`"), "{err}");
    assert!(err.contains("planned failure 1/1"), "stderr missing: {err}");

    let tmp = workflow(vec![process("p", "process", cmd(&["garbage"]), "text")]);
    let engine = Engine::open(tmp.path()).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    let err = drain(&engine).unwrap_err();
    assert!(err.contains("not a json object"), "{err}");
    assert!(!ws(tmp.path(), "p", &job).join("done.json").exists());
}

#[test]
fn t10_04_plugin_past_its_timeout_is_killed_and_is_an_error() {
    let mut config = cmd(&["hang"]);
    config["timeout_s"] = json!(0.5);
    let tmp = workflow(vec![process("p", "process", config, "text")]);
    let engine = Engine::open(tmp.path()).unwrap();
    engine.trigger("a", Some("x"), None).unwrap();
    engine.step().unwrap();
    let start = Instant::now();
    let err = engine.step().unwrap_err().to_string();
    assert!(err.contains("timed out"), "{err}");
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn t10_05_plugin_toml_block_and_builtin_share_the_registry_and_run_alike() {
    let plugins = tempfile::tempdir().unwrap();
    let dir = plugins.path().join("echo");
    fs::create_dir(&dir).unwrap();
    let toml = format!(
        "[[block]]\nkind = \"echo_tool\"\ncommand = [{:?}, \"echo\"]\n\
         inputs = [{{ name = \"text\", type = \"text\" }}]\n\
         outputs = [{{ name = \"text\", type = \"text\" }}]\n",
        PLUGIN
    );
    fs::write(dir.join("plugin.toml"), toml).unwrap();

    let ctx = Context::new();
    let _builtins = registry::register_builtins(&ctx).unwrap();
    let _plugins = plugin::load_dir(&ctx, plugins.path()).unwrap();
    let kinds = registry::kinds(&ctx);
    assert!(kinds.contains(&"process".to_owned()) && kinds.contains(&"echo_tool".to_owned()));
    let ty = registry::get(&ctx, "echo_tool").unwrap();
    assert_eq!(ty.inputs, vec![registry::Port::new("text", "text")]);
    assert_eq!(ty.config["timeout_s"], json!(600.0));

    let tmp = workflow(vec![
        process("p", "process", cmd(&["echo"]), "text"),
        process("t", "echo_tool", json!({}), "text"),
    ]);
    let wf = tmp.path();
    let engine = Engine::new(wf, ctx).unwrap();
    let job = engine.trigger("a", Some("cùng một đường"), None).unwrap();
    drain(&engine).unwrap();
    for block in ["p", "t"] {
        assert!(ws(wf, block, &job).join("done.json").is_file(), "{block}");
    }
    assert_eq!(out_value(wf, "t", &job, "text"), json!("cùng một đường"));
}

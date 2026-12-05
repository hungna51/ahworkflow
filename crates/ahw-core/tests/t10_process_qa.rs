//! QA edge cases for T10 beyond the locked tests in `t10_process.rs`.

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::{plugin, registry};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

/// manual_input `a` wired to one block `p` of `kind`.
fn workflow(kind: &str, config: Value) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1,
        "blocks": [
            { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
            { "id": "p", "kind": kind, "config": config,
              "inputs": [{ "name": "text", "type": "text" }],
              "outputs": [{ "name": "text", "type": "text" }] }],
        "wires": [{ "from": "a.text", "to": "p.text" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

fn write_plugin(dir: &Path, body: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("plugin.toml"), body).unwrap();
}

#[test]
fn plugin_toml_relative_command_resolves_in_plugin_folder_and_timeout_applies() {
    let plugins = tempfile::tempdir().unwrap();
    let dir = plugins.path().join("tool");
    fs::create_dir_all(&dir).unwrap();
    let exe = Path::new(PLUGIN).file_name().unwrap().to_str().unwrap();
    fs::copy(PLUGIN, dir.join(exe)).unwrap();
    write_plugin(
        &dir,
        &format!(
            "[[block]]\nkind = \"local_echo\"\ncommand = [{exe:?}, \"echo\"]\n\
             [[block]]\nkind = \"slow\"\ncommand = [{exe:?}, \"hang\"]\ntimeout_s = 0.5\n"
        ),
    );
    let ctx = Context::new();
    let _b = registry::register_builtins(&ctx).unwrap();
    let _p = plugin::load_dir(&ctx, plugins.path()).unwrap();

    let tmp = workflow("local_echo", json!({}));
    let engine = Engine::new(tmp.path(), ctx.clone()).unwrap();
    let job = engine.trigger("a", Some("ok"), None).unwrap();
    while engine.step().unwrap() > 0 {}
    let out = tmp
        .path()
        .join("workspaces/p")
        .join(&job)
        .join("out/text/value.json");
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(out).unwrap()).unwrap(),
        json!("ok")
    );

    let tmp = workflow("slow", json!({}));
    let engine = Engine::new(tmp.path(), ctx).unwrap();
    engine.trigger("a", Some("x"), None).unwrap();
    engine.step().unwrap();
    let start = Instant::now();
    let err = engine.step().unwrap_err().to_string();
    assert!(err.contains("timed out"), "{err}");
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn plugin_toml_kind_clashing_with_a_builtin_is_rejected() {
    let plugins = tempfile::tempdir().unwrap();
    write_plugin(
        &plugins.path().join("clash"),
        "[[block]]\nkind = \"process\"\ncommand = [\"x\"]\n",
    );
    let ctx = Context::new();
    let _b = registry::register_builtins(&ctx).unwrap();
    assert!(plugin::load_dir(&ctx, plugins.path()).is_err());
}

#[test]
fn process_block_without_command_is_a_block_error() {
    let tmp = workflow("process", json!({}));
    let engine = Engine::open(tmp.path()).unwrap();
    engine.trigger("a", Some("x"), None).unwrap();
    let mut err = None;
    for _ in 0..5 {
        match engine.step() {
            Ok(0) => break,
            Ok(_) => {}
            Err(e) => {
                err = Some(e.to_string());
                break;
            }
        }
    }
    let err = err.expect("missing command must fail the block");
    assert!(err.contains("command"), "{err}");
}

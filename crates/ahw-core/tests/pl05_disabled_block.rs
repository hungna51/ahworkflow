//! G5b P2: a block of a disabled plugin says so (PL-05).

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use ahw_core::context::Context;
use ahw_core::engine::Engine;
use ahw_core::plugins::PluginManager;
use ahw_core::registry;
use serde_json::json;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn setup(sleep: &str) -> (tempfile::TempDir, tempfile::TempDir, Context, PluginManager) {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path().join("plugins/echo");
    fs::create_dir_all(&dir).unwrap();
    let toml = format!(
        "[[block]]\nkind = \"echo_tool\"\ncommand = [{PLUGIN:?}, \"sleep\", \"{sleep}\"]\n\
         inputs = [{{ name = \"text\", type = \"text\" }}]\n\
         outputs = [{{ name = \"text\", type = \"text\" }}]\n"
    );
    fs::write(dir.join("plugin.toml"), toml).unwrap();
    let ctx = Context::new();
    let manager = PluginManager::new(ctx.clone(), data.path());

    let wf = tempfile::tempdir().unwrap();
    let doc = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "t", "kind": "echo_tool", "config": {},
          "inputs": [{ "name": "text", "type": "text" }],
          "outputs": [{ "name": "text", "type": "text" }] }
    ], "wires": [{ "from": "a.text", "to": "t.text" }] });
    fs::write(wf.path().join("workflow.json"), doc.to_string()).unwrap();
    (data, wf, ctx, manager)
}

#[test]
fn pl05_a_disabled_plugins_block_pauses_with_its_name_and_resumes_when_enabled() {
    let (_data, wf, ctx, manager) = setup("0");
    let _builtins = registry::register_builtins(&ctx).unwrap();
    let engine = Engine::new(wf.path(), ctx).unwrap();
    let job = engine.trigger("a", Some("x"), None).unwrap();
    assert_eq!(engine.step().unwrap(), 1); // a runs, the job moves to t

    manager.set_enabled("echo", false).unwrap();
    let err = engine.step().unwrap_err().to_string();
    assert!(err.contains("plugin `echo` đã tắt"), "{err}");
    assert!(!err.contains("unknown block type"), "{err}");
    let queued = fs::read_dir(wf.path().join("state/queues/t"))
        .unwrap()
        .count();
    assert_eq!(queued, 1, "the job is still queued");

    manager.set_enabled("echo", true).unwrap();
    engine.resume("t").unwrap();
    assert_eq!(engine.step().unwrap(), 1);
    assert!(
        wf.path()
            .join("workspaces/t")
            .join(&job)
            .join("done.json")
            .is_file()
    );
}

#[test]
fn pl05_a_job_running_when_the_plugin_is_disabled_finishes() {
    let (_data, wf, ctx, manager) = setup("1");
    let _builtins = registry::register_builtins(&ctx).unwrap();
    let engine = Arc::new(Engine::new(wf.path(), ctx).unwrap());
    let job = engine.trigger("a", Some("x"), None).unwrap();
    assert_eq!(engine.step().unwrap(), 1);

    let runner = {
        let engine = Arc::clone(&engine);
        std::thread::spawn(move || engine.step().map_err(|e| e.to_string()))
    };
    std::thread::sleep(Duration::from_millis(400));
    manager.set_enabled("echo", false).unwrap();
    assert_eq!(runner.join().unwrap(), Ok(1));
    assert!(
        wf.path()
            .join("workspaces/t")
            .join(&job)
            .join("done.json")
            .is_file()
    );
}

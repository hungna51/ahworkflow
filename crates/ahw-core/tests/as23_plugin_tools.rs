//! G5d1 D6: the tools of a plugin (`ai.tools`) reach the model with the level they declare
//! (AS-23), and the tools that manage plugins ask where they must (AS-24).

use std::fs;
use std::path::Path;
use std::sync::Arc;

use ahw_core::assistant::Level;
use ahw_core::assistant::tools::{Host, Tools};
use ahw_core::plugins::PluginManager;
use serde_json::{Value, json};

#[path = "support/tool_rig.rs"]
mod tool_rig;
use tool_rig::{ToolRig, rig};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn tool(name: &str, level: Option<&str>) -> String {
    let exe = PLUGIN.replace('\\', "/");
    let level = level.map_or(String::new(), |l| format!("level = \"{l}\"\n"));
    format!(
        "[[tool]]\nname = \"{name}\"\ndescription = \"d\"\n{level}command = [\"{exe}\", \"echo\"]\n\n"
    )
}

fn write_plugin(parent: &Path, id: &str, toml: &str) {
    let d = parent.join(id);
    fs::create_dir_all(&d).unwrap();
    fs::write(d.join("plugin.toml"), toml).unwrap();
}

struct Setup {
    rig: ToolRig,
    tools: Tools,
    plugins: Arc<PluginManager>,
}

fn setup() -> Setup {
    let r = rig();
    let data = r.dir.path().to_owned();
    let toml = [
        tool("t_read", Some("read")),
        tool("t_undo", Some("undoable")),
        tool("t_irr", Some("irreversible")),
        tool("t_none", None),
    ]
    .concat();
    write_plugin(&data.join("plugins"), "demo", &toml);
    let plugins = Arc::new(PluginManager::new(r.ctx.clone(), &data));
    let tools = Tools::new(r.ctx.clone(), &data, Arc::clone(&r.host) as Arc<dyn Host>)
        .with_env(|_| None)
        .with_remover(r.removed.clone())
        .with_plugins(Arc::clone(&plugins));
    Setup {
        rig: r,
        tools,
        plugins,
    }
}

fn level_of(tools: &Tools, name: &str) -> Option<Level> {
    tools
        .specs()
        .into_iter()
        .find(|t| t.spec.name == name)
        .map(|t| t.level)
}

#[test]
fn as23_plugin_tools_are_listed_with_their_declared_level_and_run() {
    let s = setup();
    assert_eq!(level_of(&s.tools, "t_read"), Some(Level::Read));
    assert_eq!(level_of(&s.tools, "t_undo"), Some(Level::Undoable));
    // `irreversible` and a tool that declares nothing both ask first.
    assert_eq!(level_of(&s.tools, "t_irr"), Some(Level::Ask));
    assert_eq!(level_of(&s.tools, "t_none"), Some(Level::Ask));
    // A level the user sets cannot lower those that ask.
    let data = s.rig.dir.path();
    ahw_core::assistant::AssistantSettings::set_level(data, "t_read", Level::Direct).unwrap();
    assert_eq!(level_of(&s.tools, "t_read"), Some(Level::Direct));
    assert_eq!(s.tools.level("t_irr", &Value::Null), Ok(Level::Ask));
    // It runs, and its result comes back.
    let out = s.tools.call("t_read", &json!({ "x": 1 }));
    assert!(out.is_ok(), "{out:?}");
    // A tool of a plugin that is off is not offered, and not run.
    s.plugins.set_enabled("demo", false).unwrap();
    assert!(level_of(&s.tools, "t_read").is_none());
    assert!(s.tools.call("t_read", &json!({})).is_err());
    s.plugins.set_enabled("demo", true).unwrap();
    assert!(level_of(&s.tools, "t_read").is_some());
}

#[test]
fn as24_managing_plugins_asks_where_it_must_and_the_install_card_lists_every_command() {
    let s = setup();
    assert_eq!(level_of(&s.tools, "install_plugin"), Some(Level::Ask));
    assert_eq!(level_of(&s.tools, "remove_plugin"), Some(Level::Ask));
    assert_eq!(
        level_of(&s.tools, "set_plugin_enabled"),
        Some(Level::Undoable)
    );
    let data = s.rig.dir.path();
    // Always-ask tools cannot be lowered.
    for t in ["install_plugin", "remove_plugin"] {
        assert!(ahw_core::assistant::AssistantSettings::set_level(data, t, Level::Direct).is_err());
    }
    // Enable and disable go straight through.
    s.tools
        .call(
            "set_plugin_enabled",
            &json!({ "plugin": "demo", "enabled": false }),
        )
        .unwrap();
    assert!(level_of(&s.tools, "t_read").is_none());
    s.tools
        .call(
            "set_plugin_enabled",
            &json!({ "plugin": "demo", "enabled": true }),
        )
        .unwrap();
    assert!(level_of(&s.tools, "t_read").is_some());
    // The card of an install names the plugin and each program it will run.
    let src = tempfile::tempdir().unwrap();
    let toml = "[[block]]\nkind = \"blk\"\ncommand = [\"prog-a\", \"--x\"]\n\n[[tool]]\nname = \"tl\"\ndescription = \"d\"\ncommand = [\"prog-b\"]\n";
    write_plugin(src.path(), "newone", toml);
    let dir = src.path().join("newone");
    let args = json!({ "path": dir.to_string_lossy() });
    let card = s.tools.describe("install_plugin", &args);
    assert!(
        card.contains("newone") && card.contains("prog-a --x") && card.contains("prog-b"),
        "{card}"
    );
    assert!(card.contains("blk") && card.contains("tl"), "{card}");
    // Nothing is installed by describing it.
    assert!(!data.join("plugins/newone").exists());
    s.tools.call("install_plugin", &args).unwrap();
    assert!(data.join("plugins/newone").is_dir());
    // Removing goes through the remover (never the real Recycle Bin).
    let card = s
        .tools
        .describe("remove_plugin", &json!({ "plugin": "newone" }));
    assert!(card.contains("newone"), "{card}");
    s.tools
        .call("remove_plugin", &json!({ "plugin": "newone" }))
        .unwrap();
    assert!(!data.join("plugins/newone").exists());
    assert_eq!(s.rig.removed.0.lock().unwrap().len(), 1);
}

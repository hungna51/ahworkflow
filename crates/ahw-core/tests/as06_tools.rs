//! G5d1 D2: the tool table and the tools that read (AS-06, AS-07, AS-10).

use std::fs;

use ahw_core::ai::tool::{self, ToolDef, ToolLevel};
use ahw_core::assistant::{AssistantSettings, Level};
use serde_json::{Value, json};

use crate::tool_rig;
use tool_rig::{KEY, rig};

#[test]
fn as06_the_table_has_every_tool_with_the_right_level() {
    let r = rig();
    let specs = r.tools.specs();
    let level = |n: &str| {
        specs
            .iter()
            .find(|s| s.spec.name == n)
            .unwrap_or_else(|| panic!("{n}"))
            .level
    };
    let read = [
        "list_workflows",
        "get_workflow",
        "get_status",
        "read_log",
        "find_files",
        "list_plugins",
        "list_models",
        "get_cost",
        "key_status",
        "open_workflow",
    ];
    let direct = ["run", "pause_block", "resume_block", "step", "create_job"];
    let undoable = [
        "add_block",
        "remove_block",
        "move_block",
        "rename_block",
        "connect",
        "disconnect",
        "set_block_config",
        "assign_model",
        "undo",
        "redo",
        "set_plugin_enabled",
    ];
    let ask = [
        "purge",
        "delete_workflow",
        "delete_workspace",
        "install_plugin",
        "remove_plugin",
        "set_key",
        "delete_key",
    ];
    for (names, want) in [
        (&read[..], Level::Read),
        (&direct[..], Level::Direct),
        (&undoable[..], Level::Undoable),
        (&ask[..], Level::Ask),
    ] {
        for n in names {
            assert_eq!(level(n), want, "{n}");
        }
    }
    assert_eq!(specs.len(), 33);
    for s in &specs {
        assert!(!s.spec.description.is_empty(), "{}", s.spec.name);
        let schema = &s.spec.input_schema;
        assert_eq!(schema["type"], "object", "{}", s.spec.name);
        let props = schema["properties"].as_object().unwrap();
        for req in schema["required"].as_array().unwrap() {
            assert!(props.contains_key(req.as_str().unwrap()), "{}", s.spec.name);
        }
    }
    // No tool takes a key value: the user types it on the card.
    let set_key = specs.iter().find(|s| s.spec.name == "set_key").unwrap();
    assert_eq!(
        set_key.spec.input_schema["properties"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["model"]
    );

    assert!(
        r.tools
            .call("no_such_tool", &json!({}))
            .unwrap_err()
            .contains("no_such_tool")
    );
    assert!(r.tools.level("no_such_tool", &Value::Null).is_err());
}

#[test]
fn as07_view_tools_return_the_data() {
    let r = rig();
    let call = |n: &str, a: Value| r.tools.call(n, &a).unwrap();

    let list = call("list_workflows", json!({}));
    let ids: Vec<&str> = list
        .as_array()
        .unwrap()
        .iter()
        .map(|w| w["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["smart", "wf"]);
    assert_eq!(
        call("get_workflow", json!({"workflow": "wf"}))["blocks"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    let status = call("get_status", json!({"workflow": "wf"}));
    assert_eq!(status["engine"], "stopped");
    assert_eq!(
        status["blocks"][0],
        json!({"id": "a", "state": {"state": "running"}})
    );
    assert_eq!(status["pending"], 0);

    assert_eq!(
        call("read_log", json!({"path": "workflows/wf/note.log"}))["text"],
        "line one\nline two\n"
    );
    let found = call("find_files", json!({"query": "NOTE"}));
    assert_eq!(found["files"], json!(["workflows/wf/note.log"]));
    assert_eq!(
        call(
            "find_files",
            json!({"query": "note", "dir": "workflows/smart"})
        )["files"],
        json!([])
    );

    assert!(
        call("list_plugins", json!({}))
            .as_array()
            .unwrap()
            .is_empty()
    );
    let models = call("list_models", json!({}));
    assert_eq!(models[0]["id"], "m1");
    assert_eq!(
        call("get_cost", json!({"workflow": "wf"}))["total"]["usd"],
        0.0
    );
    let key = call("key_status", json!({"model": "m1"}));
    assert_eq!(
        (key["source"].as_str(), key["stored"].as_bool()),
        (Some("stored"), Some(true))
    );
    assert!(
        r.tools
            .call("key_status", &json!({"model": "zz"}))
            .unwrap_err()
            .contains("zz")
    );

    assert_eq!(
        call("open_workflow", json!({"workflow": "wf"}))["opened"],
        "wf"
    );
    assert_eq!(*r.host.opened.lock().unwrap(), ["wf"]);
    assert!(
        r.tools
            .call("get_workflow", &json!({"workflow": "../x"}))
            .is_err()
    );
    assert!(
        r.tools
            .call("get_workflow", &json!({}))
            .unwrap_err()
            .contains("workflow")
    );

    // No tool ever returns the key.
    for name in ["list_workflows", "list_plugins", "list_models"] {
        assert!(!call(name, json!({})).to_string().contains(KEY), "{name}");
    }
    assert!(!key.to_string().contains(KEY));
}

#[test]
fn as07_log_and_find_stay_inside_the_data_folder() {
    let r = rig();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("secret.txt"), "x").unwrap();
    let abs = outside
        .path()
        .join("secret.txt")
        .to_string_lossy()
        .into_owned();
    for path in ["../secret.txt", "workflows/../../secret.txt", &abs] {
        assert!(
            r.tools.call("read_log", &json!({ "path": path })).is_err(),
            "{path}"
        );
    }
    for dir in ["..", &outside.path().to_string_lossy()] {
        assert!(
            r.tools
                .call("find_files", &json!({"query": "secret", "dir": dir}))
                .is_err(),
            "{dir}"
        );
    }
}

fn plugin_tool(name: &str, level: Option<ToolLevel>) -> ToolDef {
    ToolDef {
        name: name.into(),
        description: "d".into(),
        input_schema: json!({"type": "object", "properties": {}}),
        level: level.unwrap_or_default(),
        send: None,
        ask_on: None,
        command: vec!["x".into()],
        timeout_s: None,
    }
}

#[test]
fn as10_plugin_tool_levels_come_from_their_declaration() {
    let r = rig();
    let _regs: Vec<_> = [
        ("t_read", Some(ToolLevel::Read)),
        ("t_undo", Some(ToolLevel::Undoable)),
        ("t_irrev", Some(ToolLevel::Irreversible)),
        ("t_none", None),
    ]
    .into_iter()
    .map(|(n, l)| tool::register(&r.ctx, plugin_tool(n, l)).unwrap())
    .collect();
    let level = |n: &str| r.tools.level(n, &Value::Null).unwrap();
    assert_eq!(level("t_read"), Level::Read);
    assert_eq!(level("t_undo"), Level::Undoable);
    assert_eq!(level("t_irrev"), Level::Ask);
    assert_eq!(level("t_none"), Level::Ask, "no declared level: ask first");
    assert!(r.tools.specs().iter().any(|s| s.spec.name == "t_read"));

    let data = r.dir.path();
    // The user may raise a level, but never lower an irreversible tool or an always-ask one.
    AssistantSettings::set_level(data, "t_read", Level::Ask).unwrap();
    assert_eq!(level("t_read"), Level::Ask);
    AssistantSettings::set_level(data, "t_irrev", Level::Ask).unwrap();
    fs::write(
        data.join("assistant/settings.json"),
        json!({"levels": {"t_irrev": "direct", "purge": "direct", "run": "ask"}}).to_string(),
    )
    .unwrap();
    assert_eq!(level("t_irrev"), Level::Ask);
    assert_eq!(level("purge"), Level::Ask);
    assert_eq!(level("run"), Level::Ask, "a direct tool can be raised");
}

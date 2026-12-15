//! A-04 (docs/specs/G4-phong-ai-model/tests.md): a tool declared `irreversible`
//! (or with no level) does not run unless the block lists it in
//! `allow_irreversible`; the model gets "không được phép". `[[tool]]` tables
//! of `plugin.toml` register as `ai.tools`.

use std::fs;
use std::path::Path;

use ahw_core::ai::tool::{self, Grant, ToolLevel};
use ahw_core::context::Context;
use ahw_core::plugin;
use serde_json::json;

fn plugin(dir: &Path) {
    let exe = env!("CARGO_BIN_EXE_ahw-test-plugin").replace('\\', "/");
    fs::write(
        dir.join("plugin.toml"),
        format!(
            r#"
[[tool]]
name = "peek"
description = "reads"
level = "read"
command = ["{exe}", "echo"]

[[tool]]
name = "save"
description = "writes a file"
level = "irreversible"
command = ["{exe}", "write"]
input_schema = {{ type = "object" }}

[[tool]]
name = "other"
description = "no level declared"
command = ["{exe}", "write"]
"#
        ),
    )
    .unwrap();
}

fn setup() -> (
    tempfile::TempDir,
    Context,
    Vec<ahw_core::context::Registration>,
) {
    let dir = tempfile::tempdir().unwrap();
    plugin(dir.path());
    let ctx = Context::new();
    let regs = plugin::load(&ctx, dir.path()).unwrap();
    (dir, ctx, regs)
}

fn args(name: &str) -> serde_json::Value {
    json!({ "name": name, "file": "data" })
}

fn tools(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn a04_01_tool_tables_register_with_their_level_and_a_missing_level_is_irreversible() {
    let (_d, ctx, _r) = setup();
    assert_eq!(tool::names(&ctx), ["other", "peek", "save"]);
    assert_eq!(tool::get(&ctx, "peek").unwrap().level, ToolLevel::Read);
    assert_eq!(
        tool::get(&ctx, "save").unwrap().level,
        ToolLevel::Irreversible
    );
    assert_eq!(
        tool::get(&ctx, "other").unwrap().level,
        ToolLevel::Irreversible
    );
    assert_eq!(
        tool::get(&ctx, "save").unwrap().input_schema["type"],
        "object"
    );
}

#[test]
fn a04_02_an_irreversible_tool_not_allowed_does_not_run() {
    let (_d, ctx, _r) = setup();
    let ws = tempfile::tempdir().unwrap();
    let grant = Grant {
        tools: &tools(&["save"]),
        allow_irreversible: &[],
    };
    let err = tool::call(&ctx, "save", &args("out.txt"), &grant, ws.path(), "j1").unwrap_err();
    assert!(
        err.contains("không được phép") && err.contains("save"),
        "{err}"
    );
    assert!(
        !ws.path().join("out.txt").exists(),
        "the tool must not have run"
    );
    // Listing another tool as allowed does not allow this one.
    let grant = Grant {
        tools: &tools(&["save"]),
        allow_irreversible: &tools(&["peek"]),
    };
    assert!(tool::call(&ctx, "save", &args("out.txt"), &grant, ws.path(), "j1").is_err());
    assert!(!ws.path().join("out.txt").exists());
}

#[test]
fn a04_03_allowing_exactly_that_tool_runs_it() {
    let (_d, ctx, _r) = setup();
    let ws = tempfile::tempdir().unwrap();
    let grant = Grant {
        tools: &tools(&["save"]),
        allow_irreversible: &tools(&["save"]),
    };
    let out = tool::call(&ctx, "save", &args("out.txt"), &grant, ws.path(), "j1").unwrap();
    assert_eq!(out, json!("wrote"));
    assert_eq!(
        fs::read_to_string(ws.path().join("out.txt")).unwrap(),
        "data"
    );
}

#[test]
fn a04_04_a_tool_without_a_declared_level_is_treated_as_irreversible() {
    let (_d, ctx, _r) = setup();
    let ws = tempfile::tempdir().unwrap();
    let grant = Grant {
        tools: &tools(&["other"]),
        allow_irreversible: &[],
    };
    assert!(tool::call(&ctx, "other", &args("x.txt"), &grant, ws.path(), "j").is_err());
    assert!(!ws.path().join("x.txt").exists());
}

#[test]
fn a04_05_a_read_tool_needs_no_allow_but_a_tool_the_block_does_not_list_is_refused() {
    let (_d, ctx, _r) = setup();
    let ws = tempfile::tempdir().unwrap();
    let grant = Grant {
        tools: &tools(&["peek"]),
        allow_irreversible: &[],
    };
    assert!(tool::call(&ctx, "peek", &json!({"a": 1}), &grant, ws.path(), "j").is_ok());
    // `save` is allowed to be irreversible but the block never gave it that tool.
    let grant = Grant {
        tools: &tools(&["peek"]),
        allow_irreversible: &tools(&["save"]),
    };
    let err = tool::call(&ctx, "save", &args("o.txt"), &grant, ws.path(), "j").unwrap_err();
    assert!(err.contains("không được phép"), "{err}");
    assert!(!ws.path().join("o.txt").exists());
    // An unknown tool is an error for the model, not a panic.
    assert!(tool::call(&ctx, "nope", &json!({}), &grant, ws.path(), "j").is_err());
}

#[test]
fn a04_06_a_failing_tool_is_an_error_for_the_model_and_a_bad_level_is_refused_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let exe = env!("CARGO_BIN_EXE_ahw-test-plugin").replace('\\', "/");
    fs::write(
        dir.path().join("plugin.toml"),
        format!("[[tool]]\nname = \"boom\"\ndescription = \"x\"\nlevel = \"read\"\ncommand = [\"{exe}\", \"exit\", \"3\"]\n"),
    )
    .unwrap();
    let ctx = Context::new();
    let _r = plugin::load(&ctx, dir.path()).unwrap();
    let ws = tempfile::tempdir().unwrap();
    let grant = Grant {
        tools: &tools(&["boom"]),
        allow_irreversible: &[],
    };
    let err = tool::call(&ctx, "boom", &json!({}), &grant, ws.path(), "j").unwrap_err();
    assert!(err.contains("exited"), "{err}");

    fs::write(
        dir.path().join("plugin.toml"),
        "[[tool]]\nname=\"x\"\ndescription=\"x\"\nlevel=\"safe\"\ncommand=[\"a\"]\n",
    )
    .unwrap();
    assert!(plugin::load(&Context::new(), dir.path()).is_err());
}

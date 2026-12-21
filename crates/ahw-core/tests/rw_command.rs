//! G11 B2: `run_workflow` is added and set through the shared command layer and the `ahw`
//! program as any other module (tests.md RW-29).

use std::fs;
use std::process::Command;

use ahw_core::command::{Command as C, Editor};
use ahw_core::context::Context;
use ahw_core::model::{Position, Workflow};
use ahw_core::registry;
use ahw_core::types::PortTypes;
use serde_json::json;

#[test]
fn rw_29_add_and_set_run_workflow_through_commands_and_the_cli_reads_it_back() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(
        tmp.path().join("workflow.json"),
        json!({ "schema_version": 1, "blocks": [], "wires": [] }).to_string(),
    )
    .unwrap();
    let ctx = Context::new();
    let _g1 = registry::register_builtins(&ctx).unwrap();
    let _rw = registry::register_run_workflow(&ctx).unwrap();
    let mut editor = Editor::open(tmp.path(), ctx, PortTypes::default()).unwrap();
    editor
        .apply(C::AddBlock {
            kind: "run_workflow".into(),
            position: Position { x: 0.0, y: 0.0 },
        })
        .unwrap();
    let id = editor.workflow().blocks[0].id.clone();
    let config = json!({ "workflow": "__self__", "block": "x", "data_port": "text", "files_port": "", "max_depth": 5 });
    editor
        .apply(C::SetBlockConfig {
            id: id.clone(),
            config: config.clone(),
        })
        .unwrap();
    drop(editor);
    // Read back from the file, as the app and the program do.
    let wf = Workflow::load(tmp.path()).unwrap();
    assert_eq!(wf.blocks[0].kind, "run_workflow");
    assert_eq!(wf.blocks[0].config, config);
    let ports = |p: &[ahw_core::model::Port]| p.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!(ports(&wf.blocks[0].inputs), ["data", "files"]);
    assert_eq!(ports(&wf.blocks[0].outputs), ["out"]);
    let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .args(["validate", &tmp.path().display().to_string()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

//! G11 RW-29: adding and configuring `run_workflow` through `Editor` commands and the `ahw` CLI.

use std::fs;
use std::process::Command;

use ahw_core::command::{Command as C, Editor};
use ahw_core::context::Context;
use ahw_core::model::{Position, Workflow};
use ahw_core::registry;
use ahw_core::types::PortTypes;
use serde_json::json;

const AHW_BIN: &str = env!("CARGO_BIN_EXE_ahw");

#[test]
fn rw29_cli_adds_and_configures_run_workflow_matching_editor() {
    let tmp = tempfile::tempdir().unwrap();
    let data = tmp.path().join("data");
    let wfa = data.join("workflows/wfa");
    let wfb = data.join("workflows/wfb");
    fs::create_dir_all(&wfa).unwrap();
    fs::create_dir_all(&wfb).unwrap();
    fs::write(
        wfa.join("workflow.json"),
        r#"{"schema_version":1,"blocks":[]}"#,
    )
    .unwrap();
    fs::write(
        wfb.join("workflow.json"),
        r#"{"schema_version":1,"blocks":[{"id":"b_in","kind":"manual_input","inputs":[],"outputs":[{"name":"text","type":"text"}]}]}"#,
    )
    .unwrap();

    // Via `ahw` CLI: add run_workflow and update its config.
    let add_out = Command::new(AHW_BIN)
        .args(["block", "add", wfa.to_str().unwrap(), "run_workflow"])
        .env("AHW_DATA_DIR", &data)
        .output()
        .unwrap();
    assert!(
        add_out.status.success(),
        "ahw block add failed: stdout={} stderr={}",
        String::from_utf8_lossy(&add_out.stdout),
        String::from_utf8_lossy(&add_out.stderr)
    );
    let added_id = String::from_utf8_lossy(&add_out.stdout).trim().to_owned();
    assert_eq!(added_id, "run_workflow-1");

    let cfg_json = json!({
        "workflow": "wfb",
        "block": "b_in",
        "data_port": "text",
        "files_port": "",
        "max_depth": 7
    })
    .to_string();
    let cfg_out = Command::new(AHW_BIN)
        .args([
            "block",
            "config",
            wfa.to_str().unwrap(),
            &added_id,
            &cfg_json,
        ])
        .env("AHW_DATA_DIR", &data)
        .output()
        .unwrap();
    assert!(
        cfg_out.status.success(),
        "ahw block config failed: stdout={} stderr={}",
        String::from_utf8_lossy(&cfg_out.stdout),
        String::from_utf8_lossy(&cfg_out.stderr)
    );

    let wf_cli = Workflow::load(&wfa).unwrap();
    let blk_cli = wf_cli.blocks.iter().find(|b| b.id == added_id).unwrap();
    assert_eq!(blk_cli.kind, "run_workflow");
    assert_eq!(blk_cli.config["workflow"], "wfb");
    assert_eq!(blk_cli.config["block"], "b_in");
    assert_eq!(blk_cli.config["data_port"], "text");
    assert_eq!(blk_cli.config["max_depth"], 7);

    // Editor command layer produces identical result.
    let wfe = data.join("workflows/wfe");
    fs::create_dir_all(&wfe).unwrap();
    fs::write(
        wfe.join("workflow.json"),
        r#"{"schema_version":1,"blocks":[]}"#,
    )
    .unwrap();
    let ctx = Context::new();
    let _b = registry::register_builtins(&ctx).unwrap();
    let _rw = registry::register_run_workflow(&ctx).unwrap();
    let mut ed = Editor::open(&wfe, ctx, PortTypes::default()).unwrap();
    ed.apply(C::AddBlock {
        kind: "run_workflow".into(),
        position: Position::default(),
    })
    .unwrap();
    ed.apply(C::SetBlockConfig {
        id: "run_workflow-1".into(),
        config: serde_json::from_str(&cfg_json).unwrap(),
    })
    .unwrap();
    let wf_ed = Workflow::load(&wfe).unwrap();
    assert_eq!(wf_ed.blocks[0].config, blk_cli.config);
}

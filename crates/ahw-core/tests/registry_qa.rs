//! QA edge cases for T5: plugin reload and unknown test-plugin mode.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::Arc;

use ahw_core::context::Context;
use ahw_core::registry::{self, BlockType, Port};
use serde_json::Map;

fn plugin_type(kind: &str, out: &str) -> BlockType {
    BlockType {
        kind: kind.to_owned(),
        inputs: vec![],
        outputs: vec![Port::new(out, "json")],
        config: Map::new(),
        run: Arc::new(|input| Ok(input.inputs.clone())),
    }
}

#[test]
fn kind_can_register_again_after_drop() {
    let ctx = Context::new();
    drop(registry::register(&ctx, plugin_type("dxf_export", "v1")).unwrap());
    let _reg = registry::register(&ctx, plugin_type("dxf_export", "v2")).unwrap();
    assert_eq!(
        registry::get(&ctx, "dxf_export").unwrap().outputs,
        vec![Port::new("v2", "json")]
    );
    assert_eq!(registry::kinds(&ctx), ["dxf_export"]);
}

#[test]
fn test_plugin_unknown_mode_fails() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ahw-test-plugin"))
        .arg("nope")
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"job":"j1","inputs":{}}"#)
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
}

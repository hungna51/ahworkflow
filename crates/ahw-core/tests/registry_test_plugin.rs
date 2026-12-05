//! T5: block type registry and the fake plugin `ahw-test-plugin`.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::Arc;

use ahw_core::context::Context;
use ahw_core::registry::{self, BlockType, DuplicateKind, Port};
use serde_json::{Map, Value, json};

const BUILTINS: [&str; 7] = [
    "folder_watch",
    "if",
    "manual_input",
    "merge",
    "process",
    "split",
    "write_files",
];

fn plugin_type(kind: &str) -> BlockType {
    BlockType {
        kind: kind.to_owned(),
        inputs: vec![Port::new("in", "json")],
        outputs: vec![Port::new("drawing", "dxf")],
        config: Map::new(),
        run: Arc::new(|input| Ok(input.inputs.clone())),
    }
}

#[test]
fn builtins_are_listed_with_ports_and_config() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    assert_eq!(registry::kinds(&ctx), BUILTINS);

    let write = registry::get(&ctx, "write_files").unwrap();
    assert_eq!(write.inputs, vec![Port::new("in", "file")]);
    assert!(write.outputs.is_empty());
    assert_eq!(write.config.get("dir"), Some(&Value::Null));

    let watch = registry::get(&ctx, "folder_watch").unwrap();
    assert_eq!(watch.config.get("settle_ms"), Some(&json!(2000)));
}

#[test]
fn plugin_type_registers_like_a_builtin_and_unregisters_on_drop() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let reg = registry::register(&ctx, plugin_type("dxf_export")).unwrap();
    assert!(registry::kinds(&ctx).contains(&"dxf_export".to_owned()));

    let ty = registry::get(&ctx, "dxf_export").unwrap();
    let inputs = json!({ "in": { "a": 1 } });
    let input = registry::RunInput {
        job: "job1",
        workspace: Path::new("."),
        config: &ty.config,
        inputs: inputs.as_object().unwrap(),
    };
    assert_eq!((ty.run)(&input).unwrap(), *inputs.as_object().unwrap());

    drop(reg);
    assert!(registry::get(&ctx, "dxf_export").is_none());
    assert_eq!(registry::kinds(&ctx), BUILTINS);
}

#[test]
fn duplicate_kind_is_rejected_and_keeps_the_first() {
    let ctx = Context::new();
    let _regs = registry::register_builtins(&ctx).unwrap();
    let Err(err) = registry::register(&ctx, plugin_type("if")) else {
        panic!("duplicate kind accepted");
    };
    assert_eq!(err, DuplicateKind("if".to_owned()));
    assert_eq!(
        registry::get(&ctx, "if").unwrap().inputs,
        vec![Port::new("in", "json")]
    );
}

fn run_plugin(dir: &Path, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ahw-test-plugin"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

const REQUEST: &str = r#"{"job":"j1","inputs":{"in":{"x":1}}}"#;

#[test]
fn test_plugin_echoes_inputs_as_outputs() {
    let dir = tempfile::tempdir().unwrap();
    let out = run_plugin(dir.path(), &[], REQUEST);
    assert!(out.status.success());
    let reply: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(reply, json!({ "outputs": { "in": { "x": 1 } } }));
}

#[test]
fn test_plugin_fails_n_times_then_passes() {
    let dir = tempfile::tempdir().unwrap();
    for _ in 0..2 {
        let out = run_plugin(dir.path(), &["fail", "2"], REQUEST);
        assert!(!out.status.success());
        assert!(!out.stderr.is_empty());
    }
    assert!(
        run_plugin(dir.path(), &["fail", "2"], REQUEST)
            .status
            .success()
    );
}

#[test]
fn test_plugin_garbage_is_not_json() {
    let dir = tempfile::tempdir().unwrap();
    let out = run_plugin(dir.path(), &["garbage"], REQUEST);
    assert!(out.status.success());
    assert!(serde_json::from_slice::<Value>(&out.stdout).is_err());
}

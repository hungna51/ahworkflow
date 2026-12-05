//! T11: the `if` block with CEL expressions.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use ahw_core::context::{Context, Registration};
use ahw_core::engine::{Engine, EngineError};
use ahw_core::registry::{self, BlockType, Port};
use ahw_core::store::Queue;
use serde_json::{Map, Value, json};

/// A source that parses its text input as json onto `data` and passes its
/// file on, so an `if` block gets both json and files.
fn source_type() -> BlockType {
    BlockType {
        kind: "src".to_owned(),
        inputs: vec![],
        outputs: vec![Port::new("data", "json"), Port::new("file", "file")],
        config: Map::new(),
        run: Arc::new(|input| {
            let text = input.inputs["text"].as_str().unwrap_or_default();
            let mut out = Map::new();
            out.insert("data".into(), serde_json::from_str(text).unwrap());
            if let Some(f) = input.inputs.get("file") {
                out.insert("file".into(), f.clone());
            }
            Ok(out)
        }),
    }
}

/// A workflow folder: `src` wired into an `if` block `c` with `expr`.
fn workflow(expr: &str) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1,
        "blocks": [
            { "id": "a", "kind": "src", "outputs": [
                { "name": "data", "type": "json" }, { "name": "file", "type": "file" }] },
            { "id": "c", "kind": "if", "config": { "expr": expr },
              "inputs": [{ "name": "in", "type": "json" }, { "name": "file", "type": "file" }],
              "outputs": [{ "name": "true", "type": "json" }, { "name": "false", "type": "json" }] }
        ],
        "wires": [{ "from": "a.data", "to": "c.in" }, { "from": "a.file", "to": "c.file" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    fs::write(tmp.path().join("don_1.dxf"), b"x").unwrap();
    tmp
}

fn engine(wf: &Path) -> Result<(Engine, Vec<Registration>), EngineError> {
    let ctx = Context::new();
    let mut regs = registry::register_builtins(&ctx).unwrap();
    regs.push(registry::register(&ctx, source_type()).unwrap());
    Engine::new(wf, ctx).map(|e| (e, regs))
}

fn out(wf: &Path, job: &str, port: &str) -> PathBuf {
    wf.join("workspaces/c").join(job).join("out").join(port)
}

/// Runs one job with `data` through `src` and the `if` block.
fn run(expr: &str, data: Value) -> (tempfile::TempDir, String, Result<usize, EngineError>) {
    let tmp = workflow(expr);
    let wf = tmp.path();
    let (engine, _regs) = engine(wf).unwrap();
    let file = wf.join("don_1.dxf");
    let job = engine
        .trigger("a", Some(&data.to_string()), Some(&file))
        .unwrap();
    engine.step().unwrap();
    let r = engine.step();
    (tmp, job, r)
}

#[test]
fn t11_01_bad_syntax_is_refused_at_load() {
    let tmp = workflow("data.so_tam > ");
    let err = engine(tmp.path()).err().expect("load must fail");
    let msg = err.to_string();
    assert!(msg.contains("block `c`"), "{msg}");

    let out = Command::new(env!("CARGO_BIN_EXE_ahw"))
        .args(["validate"])
        .arg(tmp.path())
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn t11_02_expression_picks_the_port_from_the_data() {
    let expr = r#"data.so_tam > 5 && data.vat_lieu == "SUS""#;
    let cases = [
        (json!({ "so_tam": 7, "vat_lieu": "SUS" }), "true"),
        (json!({ "so_tam": 3, "vat_lieu": "SUS" }), "false"),
        (json!({ "so_tam": 7, "vat_lieu": "SS400" }), "false"),
    ];
    for (data, port) in cases {
        let (tmp, job, r) = run(expr, data.clone());
        r.unwrap();
        let other = if port == "true" { "false" } else { "true" };
        let got = fs::read_to_string(out(tmp.path(), &job, port).join("value.json"))
            .unwrap_or_else(|_| panic!("{data} should go to `{port}`"));
        assert_eq!(serde_json::from_str::<Value>(&got).unwrap(), data);
        assert!(!out(tmp.path(), &job, other).exists(), "{data}");
    }

    let (tmp, job, r) = run(r#"files == ["don_1.dxf"]"#, json!({}));
    r.unwrap();
    assert!(
        out(tmp.path(), &job, "true").exists(),
        "files lists the job's file names"
    );
}

#[test]
fn t11_03_runtime_error_is_a_block_error() {
    let (tmp, job, r) = run("data.so_tam > 5", json!({ "vat_lieu": "SUS" }));
    match r {
        Err(EngineError::Block { block, .. }) => assert_eq!(block, "c"),
        other => panic!("expected a block error, got {other:?}"),
    }
    let wf = tmp.path();
    assert_eq!(
        Queue::open(wf, "c").unwrap().jobs().unwrap(),
        std::slice::from_ref(&job)
    );
    assert!(!out(wf, &job, "true").exists());
    assert!(!out(wf, &job, "false").exists());
}

/// Spec story 6: a wrong type at run time, or a result that is not a bool,
/// is a block error too.
#[test]
fn t11_03_wrong_type_or_non_bool_is_a_block_error() {
    for (expr, data) in [
        ("data.so_tam > 5", json!({ "so_tam": "bay" })),
        ("data.so_tam", json!({ "so_tam": 7 })),
    ] {
        let (tmp, job, r) = run(expr, data.clone());
        assert!(
            matches!(r, Err(EngineError::Block { ref block, .. }) if block == "c"),
            "{expr} on {data}: {r:?}"
        );
        assert!(!out(tmp.path(), &job, "true").exists());
        assert!(!out(tmp.path(), &job, "false").exists());
    }
}

#[test]
fn if_without_expr_is_refused_at_load() {
    let tmp = workflow("true");
    let path = tmp.path().join("workflow.json");
    let mut wf: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    wf["blocks"][1]["config"] = json!({});
    fs::write(&path, wf.to_string()).unwrap();
    let msg = engine(tmp.path())
        .err()
        .expect("load must fail")
        .to_string();
    assert!(msg.contains("block `c`"), "{msg}");
}

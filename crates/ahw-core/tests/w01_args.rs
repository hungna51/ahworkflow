//! W-01 to W-03: `{{in.<port>[.path]}}` placeholders in a process block's
//! command and `env` (docs/specs/G3-tool-duyet-tay/tests.md).

use std::fs;
use std::path::Path;

use ahw_core::engine::Engine;
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

/// manual_input `a` -> process `j` (`request` mode: its json port `request`
/// holds `{ job, inputs: { text } }`) -> process `p` in `argv` mode.
fn workflow(command: Vec<&str>, env: Value) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    let mut cmd = vec![PLUGIN, "argv"];
    cmd.extend(command);
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "outputs": [{ "name": "text", "type": "text" }] },
        { "id": "j", "kind": "process", "config": { "command": [PLUGIN, "request"] },
          "inputs": [{ "name": "text", "type": "text" }],
          "outputs": [{ "name": "request", "type": "json" }] },
        { "id": "p", "kind": "process", "config": { "command": cmd, "env": env },
          "inputs": [{ "name": "request", "type": "json" }],
          "outputs": [{ "name": "argv", "type": "json" }, { "name": "env", "type": "json" }] }
    ], "wires": [{ "from": "a.text", "to": "j.text" }, { "from": "j.request", "to": "p.request" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    tmp
}

fn run(tmp: &Path, text: &str) -> Result<(Value, Value), String> {
    let engine = Engine::open(tmp).unwrap();
    let job = engine.trigger("a", Some(text), None).unwrap();
    while engine.step().map_err(|e| e.to_string())? > 0 {}
    let out = |port: &str| -> Value {
        let p = tmp
            .join("workspaces/p")
            .join(&job)
            .join("out")
            .join(port)
            .join("value.json");
        serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
    };
    Ok((out("argv"), out("env")))
}

#[test]
fn w01_01_hostile_text_reaches_the_tool_as_one_argument() {
    for text in [
        "a b",
        "say \"hi\"",
        "x & y",
        "x; echo pwned",
        "$(whoami)",
        "line1\nline2",
    ] {
        let tmp = workflow(vec!["{{in.request.inputs.text}}"], json!({}));
        let (argv, _) = run(tmp.path(), text).unwrap();
        assert_eq!(argv, json!([text]), "text {text:?}");
    }
}

#[test]
fn w01_02_path_whole_value_and_env_expand() {
    let tmp = workflow(
        vec!["--t={{in.request.inputs.text}}", "{{in.request.inputs}}"],
        json!({ "AHW_T": "t-{{in.request.inputs.text}}" }),
    );
    let (argv, env) = run(tmp.path(), "x y").unwrap();
    assert_eq!(argv, json!(["--t=x y", r#"{"text":"x y"}"#]));
    assert_eq!(env, json!("t-x y"));
}

#[test]
fn w01_03_unknown_variable_is_a_block_error_naming_it_and_nothing_runs() {
    for var in ["{{in.nope}}", "{{in.request.inputs.nope}}"] {
        let tmp = workflow(vec![var], json!({}));
        let err = run(tmp.path(), "x").unwrap_err();
        assert!(
            err.contains(var.trim_matches(|c| c == '{' || c == '}')),
            "{err}"
        );
        assert!(
            !tmp.path().join("workspaces/p").exists()
                || fs::read_dir(tmp.path().join("workspaces/p"))
                    .unwrap()
                    .all(|e| !e.unwrap().path().join("out/argv").exists())
        );
    }
}

#[test]
fn w03_01_command_without_placeholders_is_unchanged() {
    let tmp = workflow(vec!["plain", "--flag"], json!({}));
    let (argv, env) = run(tmp.path(), "x").unwrap();
    assert_eq!(argv, json!(["plain", "--flag"]));
    assert_eq!(env, json!(null));
}

/// `{{in.<file port>}}` is the port folder and `{{in.<file port>.N}}` the N-th file in it
/// (by name, from 0); a missing N is an error.
#[test]
fn w01_04_file_port_expands_to_its_folder_and_to_files_by_index() {
    let tmp = tempfile::tempdir().unwrap();
    let wf = json!({ "schema_version": 1, "blocks": [
        { "id": "a", "kind": "manual_input", "config": { "files_per_job": "all" },
          "outputs": [{ "name": "file", "type": "file" }] },
        { "id": "p", "kind": "process",
          "config": { "command": [PLUGIN, "argv", "{{in.file.0}}", "{{in.file.1}}"] },
          "inputs": [{ "name": "file", "type": "file" }],
          "outputs": [{ "name": "argv", "type": "json" }, { "name": "env", "type": "json" }] }
    ], "wires": [{ "from": "a.file", "to": "p.file" }] });
    fs::write(tmp.path().join("workflow.json"), wf.to_string()).unwrap();
    let files = tempfile::tempdir().unwrap();
    for n in ["b.txt", "a.txt"] {
        fs::write(files.path().join(n), n).unwrap();
    }
    let engine = Engine::open(tmp.path()).unwrap();
    // Two files in one job, so the port folder holds both.
    let jobs = engine
        .trigger_files(
            "a",
            None,
            &[
                files.path().join("b.txt").as_path(),
                files.path().join("a.txt").as_path(),
            ],
        )
        .unwrap();
    assert_eq!(jobs.len(), 1);
    while engine.step().unwrap() > 0 {}
    let argv: Value = serde_json::from_slice(
        &fs::read(
            tmp.path()
                .join("workspaces/p")
                .join(&jobs[0])
                .join("out/argv/value.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let names: Vec<&str> = argv
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            Path::new(p.as_str().unwrap())
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
        })
        .collect();
    assert_eq!(names, ["a.txt", "b.txt"], "sorted by name, from 0: {argv}");

    // A third file that is not there is an error naming the variable.
    let tmp = tempfile::tempdir().unwrap();
    let wf = wf.to_string().replace("{{in.file.1}}", "{{in.file.5}}");
    fs::write(tmp.path().join("workflow.json"), wf).unwrap();
    let engine = Engine::open(tmp.path()).unwrap();
    engine
        .trigger_files("a", None, &[files.path().join("a.txt").as_path()])
        .unwrap();
    let err = loop {
        match engine.step() {
            Ok(0) => panic!("expected an error"),
            Ok(_) => {}
            Err(e) => break e.to_string(),
        }
    };
    assert!(err.contains("in.file.5"), "{err}");
}

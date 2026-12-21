//! G8 B1, TB-04 and TB-12: what the command gets on stdin, and the old `run_tab` (spec items 5, 7, 24, N1, N4).

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::run_tab;
use ahw_core::plugin_tab::{Screen, TabBody, TabError, run_screen};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const T: Duration = Duration::from_secs(20);

fn cmd(mode: &[&str]) -> Vec<String> {
    std::iter::once(PLUGIN)
        .chain(mode.iter().copied())
        .map(str::to_owned)
        .collect()
}

/// Runs a command that prints `view` as it is.
#[allow(dead_code)]
fn show(dir: &Path, view: &Value, env: &ProcessEnv) -> Result<Screen, TabError> {
    // A button's program must be a file of the plugin folder.
    fs::write(dir.join("x.cmd"), "").unwrap();
    run_screen(dir, &cmd(&["tab", &view.to_string()]), &json!({}), env, T)
}

fn no_env() -> ProcessEnv {
    ProcessEnv::default()
}

/// What `tab-echo` saw: `{ stdin, settings, argv }`.
fn echo(dir: &Path, stdin: &Value) -> Value {
    let s = run_screen(dir, &cmd(&["tab-echo"]), stdin, &no_env(), T).unwrap();
    let TabBody::Text(text) = &s.view.body else {
        panic!()
    };
    serde_json::from_str(text).unwrap()
}

#[test]
fn tb_04_values_reach_the_command_on_stdin_only() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(echo(d.path(), &json!({}))["stdin"], json!({}));
    let thuong = json!({ "inputs": { "a": "x", "b": "" } });
    assert_eq!(echo(d.path(), &thuong)["stdin"], thuong);

    let la = "hai từ \"nháy\" 'đơn' & | > %PATH% $(x)\ndòng hai\ttab ; rm";
    let kho = json!({ "inputs": { "a": la }, "row": la });
    let thay = echo(d.path(), &kho);
    assert_eq!(thay["stdin"], kho, "unchanged, whatever it holds");
    assert_eq!(
        thay["argv"],
        json!(["tab-echo"]),
        "nothing the user typed is on the command line"
    );
}

#[test]
fn tb_12_run_tab_answers_as_before() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("x.cmd"), "").unwrap();
    let run = |view: Value| run_tab(d.path(), &cmd(&["tab", &view.to_string()]), T).unwrap();

    let bang = run(
        json!({ "view": "table", "columns": ["Mã", "SL"], "rows": [["A1", 3]],
        "actions": [{ "label": "Làm mới", "command": ["x.cmd", "--lam-moi"] }] }),
    );
    assert_eq!(
        bang.body,
        TabBody::Table {
            columns: vec!["Mã".into(), "SL".into()],
            rows: vec![vec!["A1".into(), "3".into()]]
        }
    );
    assert_eq!(
        (
            bang.actions[0].label.as_str(),
            bang.actions[0].command.len()
        ),
        ("Làm mới", 2)
    );
    assert!(!bang.truncated);
    let ds = run(json!({ "view": "list", "items": [{ "title": "t", "subtitle": "p" }] }));
    assert!(matches!(ds.body, TabBody::List(items) if items.len() == 1 && items[0].title == "t"));
    assert_eq!(
        run(json!({ "view": "text", "text": "xin chào" })).body,
        TabBody::Text("xin chào".into())
    );

    // A button with inputs is still a button to the old reader.
    let co_o = run(
        json!({ "view": "text", "text": "x", "actions": [{ "label": "Gửi", "command": ["x.cmd"],
        "timeout_s": 120, "inputs": [{ "name": "a", "label": "A", "kind": "text" }] }] }),
    );
    assert_eq!(
        (
            co_o.actions[0].label.as_str(),
            co_o.actions[0].command.as_slice()
        ),
        ("Gửi", ["x.cmd".to_owned()].as_slice())
    );
}

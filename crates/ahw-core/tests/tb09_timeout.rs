//! G8 B1, TB-09: a button's own time limit (spec items 9, 25).

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{Screen, TabError, run_screen};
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
fn show(dir: &Path, view: &Value, env: &ProcessEnv) -> Result<Screen, TabError> {
    // A button's program must be a file of the plugin folder.
    fs::write(dir.join("x.cmd"), "").unwrap();
    run_screen(dir, &cmd(&["tab", &view.to_string()]), &json!({}), env, T)
}

fn no_env() -> ProcessEnv {
    ProcessEnv::default()
}

fn button(timeout: Value) -> Value {
    let mut nut = json!({ "label": "Gửi", "command": ["x.cmd"] });
    if !timeout.is_null() {
        nut["timeout_s"] = timeout;
    }
    json!({ "view": "text", "text": "x", "actions": [nut] })
}

#[test]
fn tb_09_timeout_s_is_kept_between_1_and_600_seconds() {
    let d = tempfile::tempdir().unwrap();
    for giay in [1u64, 120, 600] {
        let s = show(d.path(), &button(json!(giay)), &no_env()).unwrap();
        assert_eq!(s.more.timeouts, [Some(Duration::from_secs(giay))]);
    }
    let khong = show(d.path(), &button(Value::Null), &no_env()).unwrap();
    assert_eq!(
        khong.more.timeouts,
        [None],
        "the caller uses its 30 seconds"
    );
    for sai in [json!(0), json!(601), json!(-5), json!("x")] {
        match show(d.path(), &button(sai.clone()), &no_env()) {
            Err(TabError::Shape(why)) => assert!(
                why.contains("actions[0]") && why.contains("timeout_s"),
                "{why}"
            ),
            other => panic!("{sai} not refused: {other:?}"),
        }
    }
}

#[test]
fn tb_09_the_limit_stops_a_command_that_runs_on() {
    let d = tempfile::tempdir().unwrap();
    let err = run_screen(
        d.path(),
        &cmd(&["sleep", "2"]),
        &json!({}),
        &no_env(),
        Duration::from_secs(1),
    )
    .unwrap_err();
    assert!(matches!(err, TabError::Timeout(_)), "{err}");
}

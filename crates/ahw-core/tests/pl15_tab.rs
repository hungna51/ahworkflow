//! G5b P5: running a plugin tab (PL-15, PL-16, PL-17).

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::plugin_tab::{MAX_ROWS, MAX_TEXT, TabBody, TabError, run_tab};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");
const T: Duration = Duration::from_secs(20);

fn cmd(mode: &[&str]) -> Vec<String> {
    std::iter::once(PLUGIN)
        .chain(mode.iter().copied())
        .map(str::to_owned)
        .collect()
}

fn run(dir: &Path, mode: &[&str]) -> Result<ahw_core::plugin_tab::TabView, TabError> {
    run_tab(dir, &cmd(mode), T)
}

#[test]
fn pl15_table_list_and_text_views_parse() {
    let d = tempfile::tempdir().unwrap();
    let v = run(
        d.path(),
        &[
            "tab",
            r#"{"view":"table","columns":["Mã","Trạng thái"],"rows":[["A1","Mới"],["A2",3]]}"#,
        ],
    )
    .unwrap();
    assert_eq!(
        v.body,
        TabBody::Table {
            columns: vec!["Mã".into(), "Trạng thái".into()],
            rows: vec![
                vec!["A1".into(), "Mới".into()],
                vec!["A2".into(), "3".into()]
            ],
        }
    );
    assert!(!v.truncated && v.actions.is_empty());
    let v = run(
        d.path(),
        &[
            "tab",
            r#"{"view":"list","items":[{"title":"a","subtitle":"b"},{"title":"c"}]}"#,
        ],
    )
    .unwrap();
    let TabBody::List(items) = v.body else {
        panic!()
    };
    assert_eq!(
        (items[0].title.as_str(), items[0].subtitle.as_str()),
        ("a", "b")
    );
    assert_eq!(items[1].subtitle, "");
    let v = run(d.path(), &["tab", r#"{"view":"text","text":"xin chào"}"#]).unwrap();
    assert_eq!(v.body, TabBody::Text("xin chào".into()));
}

#[test]
fn pl15_timeout_and_a_failing_exit_are_errors_with_stderr() {
    let d = tempfile::tempdir().unwrap();
    let err = run_tab(d.path(), &cmd(&["hang"]), Duration::from_millis(500)).unwrap_err();
    assert!(matches!(err, TabError::Timeout(_)), "{err}");
    assert!(err.to_string().contains("timed out"));
    let err = run(d.path(), &["exit", "3"]).unwrap_err();
    let TabError::Exit { code, stderr } = &err else {
        panic!("{err}")
    };
    assert_eq!(code, "3");
    assert!(stderr.contains("exiting with 3"), "{stderr}");
    let err = run_tab(d.path(), &["no-such-program-xyz".into()], T).unwrap_err();
    assert!(matches!(err, TabError::Start(_)), "{err}");
}

#[test]
fn pl16_a_wrong_shape_is_a_clear_error_never_a_panic() {
    let d = tempfile::tempdir().unwrap();
    let bad = |json: &str| run(d.path(), &["tab", json]).unwrap_err();
    assert!(matches!(bad("not json"), TabError::NotJson(_)));
    assert!(matches!(bad("[1,2]"), TabError::Shape(_)));
    assert!(bad(r#"{"rows":[]}"#).to_string().contains("view"));
    assert!(bad(r#"{"view":"chart"}"#).to_string().contains("chart"));
    let e = bad(r#"{"view":"table","columns":["a","b"],"rows":[["1","2"],["3"]]}"#).to_string();
    assert!(e.contains("row 2") && e.contains("2 columns"), "{e}");
    assert!(matches!(
        bad(r#"{"view":"table","columns":"a","rows":[]}"#),
        TabError::Shape(_)
    ));
    assert!(matches!(bad(r#"{"view":"list"}"#), TabError::Shape(_)));
    assert!(matches!(
        bad(r#"{"view":"text","text":5}"#),
        TabError::Shape(_)
    ));
    assert!(matches!(
        run(d.path(), &["tab", ""]).unwrap_err(),
        TabError::NotJson(_)
    ));
}

#[test]
fn pl16_more_than_500_rows_or_1_mb_is_cut_and_reported() {
    let d = tempfile::tempdir().unwrap();
    let v = run(d.path(), &["tab-rows", "800"]).unwrap();
    let TabBody::Table { rows, .. } = v.body else {
        panic!()
    };
    assert_eq!(rows.len(), MAX_ROWS);
    assert!(v.truncated);
    let v = run(d.path(), &["tab-rows", "500"]).unwrap();
    assert!(!v.truncated);
    let v = run(d.path(), &["tab-text", &(2 * MAX_TEXT).to_string()]).unwrap();
    let TabBody::Text(t) = v.body else { panic!() };
    assert_eq!(t.len(), MAX_TEXT);
    assert!(v.truncated);
}

#[test]
fn pl17_actions_may_only_start_the_plugin_or_a_program_on_path() {
    let d = tempfile::tempdir().unwrap();
    let helper = format!("helper{}", std::env::consts::EXE_SUFFIX);
    fs::copy(PLUGIN, d.path().join(&helper)).unwrap();
    let outside = PLUGIN; // absolute, and outside the plugin folder
    let reply = serde_json::json!({
        "view": "text", "text": "t",
        "actions": [
            { "label": "plugin", "command": [&helper, "tab-argv", "--lam-moi"] },
            { "label": "path", "command": ["cargo", "--version"] },
            { "label": "outside", "command": [outside, "tab-argv"] },
            { "label": "dotdot", "command": ["..\\x", "a"] },
            { "label": "nowhere", "command": ["no-such-program-xyz"] },
            { "label": "empty", "command": [] },
            { "label": "bad", "command": [1, 2] },
        ],
    })
    .to_string();
    let v = run(d.path(), &["tab", &reply]).unwrap();
    let labels: Vec<_> = v.actions.iter().map(|a| a.label.as_str()).collect();
    assert_eq!(labels, ["plugin", "path"]);

    // Running a kept action hands its arguments over and returns a new view.
    let new = run_tab(d.path(), &v.actions[0].command, T).unwrap();
    assert_eq!(new.body, TabBody::Text("--lam-moi".into()));
}

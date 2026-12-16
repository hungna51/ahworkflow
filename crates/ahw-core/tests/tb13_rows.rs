//! G8 B2, TB-13 to TB-15: table rows with an id and the row command (spec items 12 to 14, 37).

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::plugin_settings::ProcessEnv;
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

/// Runs a command that prints `view` as it is, in plugin folder `dir`.
fn show(dir: &Path, view: &Value) -> Result<Screen, TabError> {
    // A button's program must be a file of the plugin folder.
    fs::write(dir.join("x.cmd"), "").unwrap();
    // The view goes through a file: a long one does not fit on a command line.
    fs::write(dir.join("view.json"), view.to_string()).unwrap();
    run_screen(
        dir,
        &cmd(&["tab-file", "view.json"]),
        &json!({}),
        &ProcessEnv::default(),
        T,
    )
}

/// The reason the screen is refused.
fn refused(dir: &Path, view: &Value) -> String {
    match show(dir, view) {
        Err(TabError::Shape(why)) => why,
        other => panic!("not refused: {other:?}"),
    }
}

fn table(rows: Value, row_action: Value) -> Value {
    let mut v = json!({ "view": "table", "columns": ["Mã", "TT"], "rows": rows });
    if !row_action.is_null() {
        v["row_action"] = row_action;
    }
    v
}

#[test]
fn tb_13_rows_as_lists_and_as_objects_with_an_id() {
    let d = tempfile::tempdir().unwrap();
    let rows = json!([["A1", "Mới"], { "id": "7", "cells": ["A7", 3] }]);
    let s = show(
        d.path(),
        &table(rows.clone(), json!({ "command": ["x.cmd", "chi-tiet"] })),
    )
    .unwrap();
    let TabBody::Table { rows: o, .. } = &s.view.body else {
        panic!()
    };
    assert_eq!(
        o,
        &[
            vec!["A1".to_owned(), "Mới".into()],
            vec!["A7".into(), "3".into()]
        ]
    );
    assert_eq!(
        s.more.row_ids,
        ["", "7"],
        "one id per row, empty for a bare row"
    );
    assert_eq!(
        s.more.row_action,
        Some(vec!["x.cmd".to_owned(), "chi-tiet".into()])
    );

    let khong = show(d.path(), &table(rows, Value::Null)).unwrap();
    assert_eq!(khong.more.row_action, None);
    let lech = refused(
        d.path(),
        &table(json!([{ "id": "1", "cells": ["chỉ một ô"] }]), Value::Null),
    );
    assert!(
        lech.contains("row 1") && lech.contains("2 columns"),
        "{lech}"
    );
}

#[test]
fn tb_14_a_row_command_outside_the_plugin_is_dropped() {
    let d = tempfile::tempdir().unwrap();
    let rows = json!([{ "id": "1", "cells": ["a", "b"] }]);
    let ngoai = std::env::temp_dir().join("khong-thuoc-plugin.exe");
    for la in [json!([ngoai]), json!(["..\\ngoai.cmd"])] {
        let s = show(d.path(), &table(rows.clone(), json!({ "command": la }))).unwrap();
        assert_eq!(
            s.more.row_action, None,
            "the table reads as one without a row command"
        );
        assert_eq!(s.more.row_ids, ["1"]);
    }
    let trong = show(d.path(), &table(rows, json!({ "command": ["x.cmd"] }))).unwrap();
    assert!(trong.more.row_action.is_some());
}

#[test]
fn tb_15_the_row_command_gets_the_id_on_stdin() {
    let d = tempfile::tempdir().unwrap();
    for id in ["7", "có \"nháy\" và dấu cách"] {
        let stdin = json!({ "row": id });
        let s = run_screen(
            d.path(),
            &cmd(&["tab-echo"]),
            &stdin,
            &ProcessEnv::default(),
            T,
        )
        .unwrap();
        let TabBody::Text(text) = &s.view.body else {
            panic!()
        };
        let seen: Value = serde_json::from_str(text).unwrap();
        assert_eq!(seen["stdin"], stdin);
        assert_eq!(seen["argv"], json!(["tab-echo"]));
    }
}

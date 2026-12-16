//! G8 B2, TB-20 to TB-22: the `sections` view (spec items 20 to 23, 25, 41).

use std::fs;
use std::path::Path;
use std::time::Duration;

use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{InputKind, MAX_ROWS, Screen, TabBody, TabError, run_screen};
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

fn sections(parts: Value) -> Value {
    json!({ "view": "sections", "sections": parts, "actions": [{ "label": "Làm mới", "command": ["x.cmd"] }] })
}

#[test]
fn tb_20_four_kinds_of_section_each_with_its_own_title_buttons_and_extras() {
    let d = tempfile::tempdir().unwrap();
    let parts = json!([
        { "title": "Đơn", "view": "table", "columns": ["Mã"], "rows": [{ "id": "7", "cells": ["A7"] }],
          "row_action": { "command": ["x.cmd", "chi-tiet"] } },
        { "title": "Việc", "view": "list", "items": [{ "title": "t" }] },
        { "view": "text", "text": "ghi chú" },
        { "title": "Trao đổi", "view": "thread", "messages": [{ "text": "chào" }],
          "actions": [{ "label": "Gửi", "command": ["x.cmd", "gui"], "timeout_s": 120,
                        "inputs": [{ "name": "noi_dung", "label": "Nội dung", "kind": "multiline" }] }] },
    ]);
    let s = show(d.path(), &sections(parts)).unwrap();
    let TabBody::Sections(p) = &s.view.body else {
        panic!("{:?}", s.view.body)
    };
    let ten: Vec<&str> = p.iter().map(|x| x.title.as_str()).collect();
    assert_eq!(
        ten,
        ["Đơn", "Việc", "", "Trao đổi"],
        "a section may have no title"
    );
    assert!(matches!(&p[0].body, TabBody::Table { rows, .. } if rows.len() == 1));
    assert_eq!(
        (p[0].more.row_ids.as_slice(), p[0].more.row_action.is_some()),
        (["7".to_owned()].as_slice(), true)
    );
    assert!(matches!(&p[1].body, TabBody::List(i) if i.len() == 1));
    assert_eq!(p[2].body, TabBody::Text("ghi chú".into()));
    assert!(matches!(&p[3].body, TabBody::Thread(m) if m.len() == 1));
    assert_eq!(p[3].actions[0].label, "Gửi");
    assert_eq!(p[3].more.inputs[0][0].kind, InputKind::Multiline);
    assert_eq!(p[3].more.timeouts, [Some(Duration::from_secs(120))]);
    assert!(p[0].actions.is_empty() && p[0].more.inputs.is_empty());
    // The buttons of the whole screen stay with the screen.
    assert_eq!(s.view.actions.len(), 1);
    assert_eq!(
        (s.view.actions[0].label.as_str(), s.more.inputs.len()),
        ("Làm mới", 1)
    );
}

#[test]
fn tb_21_no_nesting_twelve_sections_at_most_and_known_views_only() {
    let d = tempfile::tempdir().unwrap();
    let chu = |n: usize| -> Vec<Value> {
        (0..n)
            .map(|i| json!({ "view": "text", "text": i.to_string() }))
            .collect()
    };
    let long = refused(
        d.path(),
        &sections(json!([{ "view": "text", "text": "a" }, { "view": "sections", "sections": [] }])),
    );
    assert!(long.contains("sections[1]"), "{long}");
    let nhieu = refused(d.path(), &sections(json!(chu(13))));
    assert!(nhieu.contains("12"), "{nhieu}");
    assert!(show(d.path(), &sections(json!(chu(12)))).is_ok());
    let la = refused(d.path(), &sections(json!([{ "view": "bieu-do" }])));
    assert!(la.contains("sections[0]") && la.contains("bieu-do"), "{la}");
}

#[test]
fn tb_22_a_long_section_is_cut_by_itself_and_the_screen_says_so() {
    let d = tempfile::tempdir().unwrap();
    let dong = |n: usize| -> Vec<Value> { (0..n).map(|i| json!([i])).collect() };
    let parts = json!([
        { "view": "table", "columns": ["n"], "rows": dong(600) },
        { "view": "table", "columns": ["n"], "rows": dong(3) },
    ]);
    let s = show(d.path(), &sections(parts)).unwrap();
    let TabBody::Sections(p) = &s.view.body else {
        panic!()
    };
    let so = |i: usize| match &p[i].body {
        TabBody::Table { rows, .. } => rows.len(),
        _ => panic!(),
    };
    assert_eq!((so(0), so(1), s.view.truncated), (MAX_ROWS, 3, true));
}

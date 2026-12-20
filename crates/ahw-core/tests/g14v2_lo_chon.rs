//! G14 v2 A6, BG-130 to BG-134: paging of the Orders tab (items 12) and the command that edits
//! several orders (item 14). The plugin is the fake one of the tests.

use std::fs;
use std::time::Duration;

use ahw_core::plugin_bang::{Orders, many_command, many_stdin, page_stdin};
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{MAX_RICH_ROWS, More, Screen, TabBody, run_screen};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn show(view: &Value) -> Screen {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("x.cmd"), "").unwrap();
    fs::write(d.path().join("view.json"), view.to_string()).unwrap();
    let cmd = [PLUGIN, "tab-file", "view.json"].map(str::to_owned);
    run_screen(
        d.path(),
        &cmd,
        &json!({}),
        &ProcessEnv::default(),
        Duration::from_secs(20),
    )
    .unwrap()
}

/// A page of `n` orders numbered from `from`, with the cursor `next` (none on the last page).
fn page(from: usize, n: usize, next: Option<&str>) -> (Box<Orders>, More) {
    let dong: Vec<Value> = (from..from + n)
        .map(|i| json!({ "id": i.to_string(), "cells": [format!("AB-{i}")] }))
        .collect();
    let s = show(&json!({
        "view": "bang_don", "nguon": "Đơn hàng", "columns": ["Mã đơn"], "dong": dong,
        "has_more": next.is_some(), "con_tro": next, "tong": 5000
    }));
    let TabBody::Orders(o) = s.view.body else {
        panic!("not an orders screen");
    };
    (o, s.more)
}

/// BG-130: the next page goes under the rows kept, and the cursor and `has_more` are the new page's.
#[test]
fn bg_130_a_page_is_appended() {
    let (mut o, mut more) = page(0, 100, Some("c1"));
    let (next, next_more) = page(100, 100, None);
    let dropped = o.append(&mut more, *next, next_more);
    assert_eq!(dropped, 0);
    assert_eq!(o.rows.len(), 200);
    assert_eq!((more.row_ids.len(), more.cells.len()), (200, 200));
    assert_eq!(more.row_ids[100], "100");
    assert!(!o.has_more && o.cursor.is_none());
    assert_eq!(o.total, Some(5000));
}

/// BG-131: past 2000 rows the first ones go, every list of the screen stays the same length.
#[test]
fn bg_131_the_first_rows_go_past_2000() {
    let (mut o, mut more) = page(0, 500, Some("c"));
    for k in 1..=3 {
        let (next, next_more) = page(k * 500, 500, Some("c"));
        assert_eq!(o.append(&mut more, *next, next_more), 0);
    }
    assert_eq!(o.rows.len(), MAX_RICH_ROWS);
    let (more_page, more_more) = page(2000, 600, None);
    let dropped = o.append(&mut more, *more_page, more_more);
    assert_eq!(dropped, 600);
    assert_eq!(o.rows.len(), MAX_RICH_ROWS);
    assert_eq!(more.row_ids.first().map(String::as_str), Some("600"));
    assert_eq!(more.row_ids.last().map(String::as_str), Some("2599"));
    for n in [
        o.row_groups.len(),
        more.cells.len(),
        more.row_color.len(),
        more.group.len(),
    ] {
        assert_eq!(n, MAX_RICH_ROWS);
    }
}

/// BG-132: a page asks with the query of the first page and the cursor; `mo_tab` is not sent again.
#[test]
fn bg_132_page_stdin_keeps_the_query() {
    let last = json!({ "inputs": { "nguon": "Đơn hàng" },
        "truy_van": { "che_do_xem": "ALL", "loc": { "TT": ["A"] }, "mo_tab": true } });
    let v = page_stdin(&last, "abc", None);
    assert_eq!(
        v,
        json!({ "inputs": { "nguon": "Đơn hàng" },
            "truy_van": { "che_do_xem": "ALL", "loc": { "TT": ["A"] }, "con_tro": "abc" } })
    );
}

/// BG-135: after a search the next page sends `ids` of the first answer and not `tim` (contract, Tìm kiếm).
#[test]
fn bg_135_a_search_pages_by_ids() {
    let last = json!({ "inputs": { "nguon": "Đơn hàng" },
        "truy_van": { "che_do_xem": "ALL", "tim": { "chuoi": "ab" } } });
    let v = page_stdin(&last, "c2", Some(&["812".to_owned(), "77".to_owned()]));
    assert_eq!(
        v["truy_van"],
        json!({ "che_do_xem": "ALL", "ids": ["812", "77"], "con_tro": "c2" })
    );
    let s = show(&json!({
        "view": "bang_don", "nguon": "Đơn hàng", "columns": ["Mã đơn"],
        "dong": [{ "id": "812", "cells": ["AB-812"] }], "has_more": true, "con_tro": "c2",
        "tim": { "tong": 3, "ids": [812, 77] }
    }));
    let TabBody::Orders(o) = s.view.body else {
        panic!()
    };
    assert_eq!(o.search_ids, Some(vec!["812".to_owned(), "77".to_owned()]));
}

/// BG-133: `tab sua-nhieu` is the plugin's command beside `tab don`, and its stdin is the contract's.
#[test]
fn bg_133_edit_many_command_and_stdin() {
    let own = ["p", "tab", "don"].map(str::to_owned);
    assert_eq!(
        many_command(&own),
        Some(["p", "tab", "sua-nhieu"].map(str::to_owned).to_vec())
    );
    assert_eq!(many_command(&["p".to_owned(), "x".to_owned()]), None);
    let v = many_stdin(
        "Đơn hàng",
        &["12".into(), "15".into()],
        &json!({ "TT": ["A"], "HAN": null }),
    );
    assert_eq!(
        v,
        json!({ "inputs": { "nguon": "Đơn hàng" }, "ids": ["12", "15"], "o": { "TT": ["A"], "HAN": null } })
    );
}

/// BG-134: the answer of `sua-nhieu` is read: the orders written and each one that failed with its reason.
#[test]
fn bg_134_edit_many_answer() {
    let s = show(&json!({
        "view": "sua_nhieu", "nguon": "Đơn hàng", "da_sua": ["12"],
        "loi": [{ "id": "15", "ly_do": "Không có quyền" }]
    }));
    let TabBody::Edited(e) = s.view.body else {
        panic!("not an edited screen");
    };
    assert_eq!(e.done, ["12"]);
    assert_eq!(e.failed, [("15".to_owned(), "Không có quyền".to_owned())]);
}

/// BG-136: an order that comes twice (the cursor is by position) is kept once; the same order in another group stays.
#[test]
fn bg_136_append_skips_repeated_orders() {
    let (mut o, mut more) = page(0, 100, Some("c1"));
    let (next, next_more) = page(90, 20, None);
    o.append(&mut more, *next, next_more);
    assert_eq!(o.rows.len(), 110);
    assert_eq!(more.row_ids.last().map(String::as_str), Some("109"));
    assert_eq!(more.row_ids.len(), 110);
}

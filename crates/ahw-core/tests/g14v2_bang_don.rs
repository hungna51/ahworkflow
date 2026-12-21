//! G14 v2 A3, BG-94 to BG-102: the `bang_don` screen, the query of a run and the saved-view command
//! of the plugin contract (`docs/specs/G14-v2/hop-dong.md`). The plugin is the fake one of the tests.

use std::fs;
use std::time::Duration;

use ahw_core::plugin_bang::{
    Filter, Query, Rel, Sort, ViewOp, first_stdin, is_orders_command, row_keys, run_stdin,
    views_command,
};
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{Cell, FieldKind, Screen, TabBody, TabError, run_screen};
use serde_json::{Value, json};

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn show(view: &Value) -> Result<Screen, TabError> {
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
}

/// A page of the Orders tab as the contract shows it: grouped by `TT`, one ID in two groups.
fn page() -> Value {
    json!({
        "view": "bang_don",
        "nguon": "Đơn hàng",
        "che_do_xem": "Tiến độ",
        "ap_dung": {
            "nhom": [{ "cot": "TT" }],
            "sap_xep": { "cot": "SL", "giam": true },
            "loc": { "NL": ["@Me", "An"], "HAN": { "tuong_doi": "qua_han" } }
        },
        "ds_che_do_xem": [
            { "ten": "ALL", "co_san": true, "ba": { "nhom": [], "sap_xep": null, "loc": {} } },
            { "ten": "Việc gấp", "co_san": false,
              "ba": { "nhom": [{ "cot": "TT" }], "sap_xep": null, "loc": { "TT": ["A"] } } }
        ],
        "cot": [
            { "ten": "TT", "ten_hien": "Trạng thái", "kieu": "multichoice", "nhieu": true,
              "lua_chon": [{ "gia_tri": "Đang check", "mau": "#F2C94C" }, { "gia_tri": "Xong" }] },
            { "ten": "NL", "ten_hien": "Người làm", "kieu": "person", "nhieu": false },
            { "ten": "HAN", "ten_hien": "Hạn", "kieu": "date", "nhieu": false }
        ],
        "cot_hien": ["LinkTitle", "TT"],
        "columns": ["Mã đơn", "Trạng thái"],
        "dong": [
            { "group": { "label": "Đang check", "count": 2, "level": 1 } },
            { "id": "12", "cells": ["AB-12", "Đang check, Xong"], "nhom": ["Đang check"] },
            { "group": { "label": "Xong", "count": 1, "level": 1 } },
            { "id": "12", "cells": ["AB-12", "Đang check, Xong"], "nhom": ["Xong"], "color": "#F5A9D0" }
        ],
        "nhom": [{ "cot": "TT", "cap": 1 }],
        "has_more": true,
        "con_tro": "abc",
        "tong": 183,
        "ghi_chu": ["Chế độ xem không còn."]
    })
}

fn orders(v: &Value) -> (Box<ahw_core::plugin_bang::Orders>, Screen) {
    let s = show(v).unwrap();
    let TabBody::Orders(o) = s.view.body.clone() else {
        panic!("not an orders screen: {:?}", s.view.body);
    };
    (o, s)
}

/// BG-94: the columns, the applied triple, the views and the paging fields are read.
#[test]
fn bg_94_reads_the_screen() {
    let (o, _) = orders(&page());
    assert_eq!(
        (o.source.as_str(), o.view.as_str()),
        ("Đơn hàng", "Tiến độ")
    );
    assert_eq!(o.cols.len(), 3);
    assert_eq!(o.cols[0].kind, FieldKind::MultiChoice);
    assert!(o.cols[0].multi);
    assert_eq!(o.cols[0].choices[0].label, "Đang check");
    assert!(o.cols[0].choices[0].color.is_some() && o.cols[0].choices[1].color.is_none());
    assert_eq!(o.cols[1].kind, FieldKind::Person);
    assert_eq!(o.label("HAN"), "Hạn");
    assert_eq!(o.label("lạ"), "lạ");
    assert_eq!(o.shown_at("TT"), Some(1));
    assert_eq!(o.shown_at("HAN"), None);
    assert_eq!(o.applied.group, ["TT"]);
    assert_eq!(
        o.applied.sort,
        Some(Sort {
            col: "SL".into(),
            desc: true
        })
    );
    assert_eq!(
        o.applied.filter["NL"],
        Filter::Values(vec!["@Me".into(), "An".into()])
    );
    assert_eq!(o.applied.filter["HAN"], Filter::Rel(Rel::Overdue));
    assert_eq!(o.views.len(), 2);
    assert!(o.views[0].built_in && !o.views[1].built_in);
    assert_eq!(
        o.views[1].query.filter["TT"],
        Filter::Values(vec!["A".into()])
    );
    assert!(o.has_more);
    assert_eq!((o.cursor.as_deref(), o.total), (Some("abc"), Some(183)));
    assert_eq!(o.notes, ["Chế độ xem không còn."]);
    // The contract does not list the sources: the one that ran is the only one known.
    assert_eq!(o.sources, ["Đơn hàng"]);
}

/// BG-95: group rows and the groups of a data row; the table is rich even when every cell is text.
#[test]
fn bg_95_rows_are_rich_and_keep_their_groups() {
    let (o, s) = orders(&page());
    assert_eq!(o.rows.len(), 4);
    assert_eq!(o.row_groups[1], ["Đang check"]);
    assert!(o.row_groups[0].is_empty());
    assert_eq!(s.more.group[0].as_ref().unwrap().count, 2);
    assert_eq!(s.more.row_ids, ["", "12", "", "12"]);
    assert_eq!(s.more.cells.len(), 4);
    assert!(matches!(s.more.cells[1][0], Cell::Text(_)));
    // The plugin may send `nguon_ds` (optional); the running source is always in the list.
    let mut v = page();
    v["nguon_ds"] = json!(["Đơn hàng", "Báo giá"]);
    assert_eq!(orders(&v).0.sources, ["Đơn hàng", "Báo giá"]);
    v["nguon_ds"] = json!(["Báo giá"]);
    assert_eq!(orders(&v).0.sources, ["Báo giá", "Đơn hàng"]);
    // No group and no filter: nothing of them is invented.
    let mut v = page();
    v["ap_dung"] = json!({ "nhom": [], "sap_xep": null, "loc": {} });
    v["dong"] = json!([{ "id": "1", "cells": ["A", "B"] }]);
    let (o, _) = orders(&v);
    assert!(o.applied.is_empty());
    assert!(o.row_groups[0].is_empty());
}

/// BG-96: a column of an unknown kind, a filter that is neither a list nor `tuong_doi`, a bad row.
#[test]
fn bg_96_refuses_a_wrong_screen() {
    let why = |v: Value| match show(&v) {
        Err(TabError::Shape(w)) => w,
        other => panic!("not refused: {other:?}"),
    };
    let mut v = page();
    v["cot"][0]["kieu"] = json!("lạ");
    assert!(why(v).contains("kieu"));
    let mut v = page();
    v["ap_dung"]["loc"] = json!({ "HAN": { "tuong_doi": "mai" } });
    assert!(why(v).contains("qua_han"));
    let mut v = page();
    v["ap_dung"]["loc"] = json!({ "HAN": 5 });
    assert!(why(v).contains("list"));
    let mut v = page();
    v["dong"][1]["cells"] = json!(["chỉ một ô"]);
    assert!(why(v).contains("cells"));
    // A bang_don is the screen itself, not a part of sections.
    let nested = json!({ "view": "sections", "sections": [page()] });
    assert!(matches!(show(&nested), Err(TabError::Shape(_))));
}

/// BG-97: the Group menu: level 1, level 2, a third replaces level 2, a used column leaves.
#[test]
fn bg_97_group_menu() {
    let q = Query::default().pick_group("A");
    assert_eq!((q.level("A"), q.level("B")), (Some(1), None));
    let q = q.pick_group("B");
    assert_eq!((q.level("A"), q.level("B")), (Some(1), Some(2)));
    let q3 = q.pick_group("C");
    assert_eq!(q3.group, ["A", "C"]);
    // A level 1 that leaves moves level 2 up.
    let q = q.pick_group("A");
    assert_eq!(q.group, ["B"]);
    assert_eq!(q.level("B"), Some(1));
    // "Bỏ nhóm" keeps the sort and the filters.
    let q = Query::default()
        .pick_group("A")
        .pick_sort("A")
        .toggle_value("A", "x")
        .no_group();
    assert!(q.group.is_empty() && q.sort.is_some() && q.filters_on() == 1);
}

/// BG-98: the Sort menu: A→Z, again Z→A, another column starts at A→Z, "Bỏ sắp xếp".
#[test]
fn bg_98_sort_menu() {
    let q = Query::default().pick_sort("A");
    assert_eq!(q.sort.as_ref().map(|s| s.desc), Some(false));
    let q = q.pick_sort("A");
    assert_eq!(q.sort.as_ref().map(|s| s.desc), Some(true));
    let q = q.pick_sort("A");
    assert_eq!(q.sort.as_ref().map(|s| s.desc), Some(false));
    let q = q.pick_sort("A").pick_sort("B");
    assert_eq!(
        q.sort.as_ref().map(|s| (s.col.as_str(), s.desc)),
        Some(("B", false))
    );
    assert!(q.no_sort().sort.is_none());
}

/// BG-99: Filters: values of a column are OR, columns are AND; a relative date replaces the values.
#[test]
fn bg_99_filters() {
    let q = Query::default()
        .toggle_value("TT", "A")
        .toggle_value("TT", "B")
        .toggle_value("NL", "@Me");
    assert!(q.ticked("TT", "A") && q.ticked("TT", "B") && q.ticked("NL", "@Me"));
    assert_eq!(q.filters_on(), 2);
    let q = q.toggle_value("TT", "A");
    assert!(!q.ticked("TT", "A") && q.ticked("TT", "B"));
    // The last value unticked leaves no empty filter.
    assert_eq!(q.toggle_value("TT", "B").filters_on(), 1);
    let q = q.toggle_rel("HAN", Rel::Overdue);
    assert!(q.ticked_rel("HAN", Rel::Overdue));
    let q = q.toggle_rel("HAN", Rel::Week);
    assert!(q.ticked_rel("HAN", Rel::Week) && !q.ticked_rel("HAN", Rel::Overdue));
    // A value ticked after a relative date replaces it.
    let q = q.toggle_value("HAN", "2099-01-05");
    assert!(q.ticked("HAN", "2099-01-05") && !q.ticked_rel("HAN", Rel::Week));
    assert!(q.no_filter().is_empty());
    // The JSON a run sends is the JSON the plugin reads back.
    let q = q
        .toggle_rel("NL", Rel::Today)
        .pick_group("TT")
        .pick_sort("HAN")
        .pick_sort("HAN");
    let j = q.to_json();
    assert_eq!(j["nhom"], json!([{ "cot": "TT" }]));
    assert_eq!(j["sap_xep"], json!({ "cot": "HAN", "giam": true }));
    assert_eq!(j["loc"]["NL"], json!({ "tuong_doi": "hom_nay" }));
    let mut v = page();
    v["ap_dung"] = j;
    assert_eq!(orders(&v).0.applied, q);
}

/// BG-100: the stdin of the first run, of a run with the working state, and of the view commands.
#[test]
fn bg_100_stdin() {
    assert_eq!(first_stdin(), json!({ "truy_van": {} }));
    // A saved view alone: the plugin applies its triple.
    assert_eq!(
        run_stdin("Báo giá", "Việc gấp", None),
        json!({ "inputs": { "nguon": "Báo giá" }, "truy_van": { "che_do_xem": "Việc gấp" } })
    );
    // The working state replaces the view's: `[]`, `null` and `{}` are sent, not left out.
    let s = run_stdin("Đơn hàng", "ALL", Some(&Query::default()));
    assert_eq!(s["truy_van"]["nhom"], json!([]));
    assert_eq!(s["truy_van"]["sap_xep"], Value::Null);
    assert_eq!(s["truy_van"]["loc"], json!({}));
    assert!(s["truy_van"].get("con_tro").is_none());
    let q = Query::default().toggle_value("TT", "A");
    let save = ViewOp::Save {
        name: "Việc gấp".into(),
        query: q,
        rules: vec![],
    }
    .stdin("Đơn hàng");
    assert_eq!(save["thao_tac"], "luu");
    assert_eq!(save["ten"], "Việc gấp");
    assert_eq!(save["truy_van"]["loc"], json!({ "TT": ["A"] }));
    assert!(save.get("mau").is_none());
    let rule = ahw_core::plugin_mau::Rule {
        column: "TT".into(),
        condition: "bang".into(),
        value: "A".into(),
        color: "#F4B6B6".into(),
        missing: false,
    };
    let save_rules = ViewOp::Save {
        name: "Có màu".into(),
        query: Query::default(),
        rules: vec![rule.clone()],
    }
    .stdin("Đơn hàng");
    assert_eq!(save_rules["mau"][0]["cot"], "TT");
    let set_rules = ViewOp::SetRules {
        name: "ALL".into(),
        rules: vec![rule],
    }
    .stdin("Đơn hàng");
    assert_eq!(set_rules["thao_tac"], "mau_ghi");
    assert_eq!(set_rules["ten"], "ALL");
    assert_eq!(set_rules["mau"][0]["mau"], "#F4B6B6");
    let rename = ViewOp::Rename {
        name: "a".into(),
        new: "b".into(),
    }
    .stdin("Đơn hàng");
    assert_eq!(
        (&rename["thao_tac"], &rename["ten_moi"]),
        (&json!("doi_ten"), &json!("b"))
    );
    let del = ViewOp::Delete { name: "a".into() }.stdin("Đơn hàng");
    assert_eq!(del["thao_tac"], "xoa");
    let set_def = ViewOp::SetDefault {
        name: "Việc gấp".into(),
    }
    .stdin("Đơn hàng");
    assert_eq!(
        (&set_def["thao_tac"], &set_def["ten"]),
        (&json!("mac_dinh"), &json!("Việc gấp"))
    );
    let clear_def = ViewOp::ClearDefault.stdin("Đơn hàng");
    assert_eq!(clear_def["thao_tac"], "bo_mac_dinh");
    let overwrite = ViewOp::Overwrite {
        name: "Việc gấp".into(),
        query: Query::default().toggle_value("TT", "B"),
    }
    .stdin("Đơn hàng");
    assert_eq!(overwrite["thao_tac"], "ghi_de");
    assert_eq!(overwrite["ten"], "Việc gấp");
    assert_eq!(overwrite["truy_van"]["loc"], json!({ "TT": ["B"] }));
    let own = ["teams-plugin.exe", "tab", "don"]
        .map(str::to_owned)
        .to_vec();
    assert!(is_orders_command(&own));
    assert_eq!(views_command(&own).unwrap()[2], "che-do-xem-luu");
    let other = ["teams-plugin.exe", "tab", "kho"]
        .map(str::to_owned)
        .to_vec();
    assert!(!is_orders_command(&other) && views_command(&other).is_none());
}

#[test]
fn cd_01_views_of_reads_default_flag_and_accepts_older_plugin() {
    let mut p = page();
    p["ds_che_do_xem"] = json!([
        { "ten": "ALL", "co_san": true, "mac_dinh": false, "ba": { "nhom": [], "sap_xep": null, "loc": {} } },
        { "ten": "Việc gấp", "co_san": false, "mac_dinh": true, "ba": { "nhom": [], "sap_xep": null, "loc": {} } },
    ]);
    let (o, _) = orders(&p);
    assert!(!o.views[0].default);
    assert!(o.views[1].default);

    // Older plugin without `mac_dinh` or `mau`: defaults to `false` and empty rules.
    p["ds_che_do_xem"] = json!([
        { "ten": "ALL", "co_san": true, "ba": { "nhom": [], "sap_xep": null, "loc": {} } },
    ]);
    let (o, _) = orders(&p);
    assert!(!o.views[0].default);
    assert!(o.views[0].rules.is_empty());

    // Rules array is parsed including `khong_con`.
    p["ds_che_do_xem"] = json!([
        {
            "ten": "ALL",
            "co_san": true,
            "mac_dinh": true,
            "ba": { "nhom": [], "sap_xep": null, "loc": {} },
            "mau": [
                { "cot": "TT", "dieu_kien": "bang", "gia_tri": "A", "mau": "#F4B6B6", "khong_con": true }
            ]
        },
    ]);
    let (o, _) = orders(&p);
    assert_eq!(o.views[0].rules.len(), 1);
    assert!(o.views[0].rules[0].missing);
}

/// BG-101: one `ID` in two groups gives two different row keys; a repeated key is numbered.
#[test]
fn bg_101_row_keys_are_group_and_id() {
    let (o, s) = orders(&page());
    let keys = row_keys(&s.more, &o.row_groups);
    assert_eq!(keys.len(), 4);
    assert_ne!(keys[1], keys[3]);
    let all: std::collections::BTreeSet<_> = keys.iter().collect();
    assert_eq!(all.len(), 4);
    // The same `ID` twice in one group (a glitch of the plugin) is still not a clash.
    let mut v = page();
    v["dong"][3]["nhom"] = json!(["Đang check"]);
    v["dong"][3]["id"] = json!("12");
    let (o, s) = orders(&v);
    let keys = row_keys(&s.more, &o.row_groups);
    assert_ne!(keys[1], keys[3]);
    // Two level-2 groups of the same name under different level-1 groups differ.
    let mut v = page();
    v["dong"] = json!([
        { "group": { "label": "A", "count": 1, "level": 1 } },
        { "group": { "label": "x", "count": 1, "level": 2 } },
        { "group": { "label": "B", "count": 1, "level": 1 } },
        { "group": { "label": "x", "count": 1, "level": 2 } }
    ]);
    let (o, s) = orders(&v);
    let keys = row_keys(&s.more, &o.row_groups);
    assert_ne!(keys[1], keys[3]);
}

/// BG-102: the answer of the saved-view command.
#[test]
fn bg_102_saved_views_answer() {
    let v = json!({
        "view": "che_do_xem_ds",
        "nguon": "Đơn hàng",
        "ds_che_do_xem": [
            { "ten": "ALL", "co_san": true, "ba": { "nhom": [], "sap_xep": null, "loc": {} } },
            { "ten": "Việc gấp", "co_san": false, "ba": { "nhom": [], "sap_xep": null, "loc": { "TT": ["A"] } } }
        ],
        "thong_bao": "Đã lưu chế độ xem."
    });
    let TabBody::Views(w) = show(&v).unwrap().view.body else {
        panic!("not a views screen");
    };
    assert_eq!(w.source, "Đơn hàng");
    assert_eq!(w.views.len(), 2);
    assert_eq!(w.message, "Đã lưu chế độ xem.");
    // Only the screen itself may be one.
    let nested = json!({ "view": "sections", "sections": [v] });
    assert!(matches!(show(&nested), Err(TabError::Shape(_))));
}

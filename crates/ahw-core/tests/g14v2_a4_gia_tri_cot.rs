//! G14 v2 A4: the answer of `truy_van.gia_tri_cot` (distinct values of a column) and its stdin.

use std::fs;
use std::time::Duration;

use ahw_core::plugin_bang::values_stdin;
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{TabBody, run_screen};
use serde_json::json;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

/// The blank value has no row in Filters; the others keep the plugin's order.
#[test]
fn gt_01_values_answer() {
    let v = json!({
        "view": "gia_tri_cot", "nguon": "Đơn hàng", "cot": "Người check",
        "gia_tri": [
            { "gia_tri": "", "so_don": 3 },
            { "gia_tri": "An", "so_don": 2 },
            { "gia_tri": "Bình", "so_don": 1 }
        ],
        "du": true
    });
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("x.cmd"), "").unwrap();
    fs::write(d.path().join("view.json"), v.to_string()).unwrap();
    let cmd = [PLUGIN, "tab-file", "view.json"].map(str::to_owned);
    let s = run_screen(
        d.path(),
        &cmd,
        &json!({}),
        &ProcessEnv::default(),
        Duration::from_secs(20),
    )
    .unwrap();
    let TabBody::Values(w) = s.view.body else {
        panic!("not a values screen");
    };
    assert_eq!(w.col, "Người check");
    assert_eq!(w.values, ["An", "Bình"]);
}

#[test]
fn gt_02_stdin_names_source_and_column() {
    let s = values_stdin("Báo giá", "Hạn");
    assert_eq!(s["inputs"]["nguon"], "Báo giá");
    assert_eq!(s["truy_van"]["gia_tri_cot"], "Hạn");
}

fn show(v: &serde_json::Value) -> ahw_core::plugin_tab::Screen {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("x.cmd"), "").unwrap();
    fs::write(d.path().join("view.json"), v.to_string()).unwrap();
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

/// The plugin lists its sources as `[{ten, ten_hien}]`; both source tabs must show.
#[test]
fn gt_03_sources_as_objects() {
    let v = json!({
        "view": "bang_don", "nguon": "Đơn hàng",
        "nguon_ds": [{ "ten": "Đơn hàng", "ten_hien": "Đơn hàng" }, { "ten": "Báo giá", "ten_hien": "Báo giá" }],
        "cot": [
            { "ten": "A", "ten_hien": "Mã", "kieu": "text", "nhieu": false },
            { "ten": "B", "ten_hien": "Mã", "kieu": "text", "nhieu": false },
            { "ten": "C", "ten_hien": "Ẩn", "kieu": "text", "nhieu": false }
        ],
        "cot_hien": ["A"], "columns": ["Mã"], "dong": [], "has_more": false, "con_tro": null, "tong": 0
    });
    let TabBody::Orders(o) = show(&v).view.body else {
        panic!("not an orders screen");
    };
    assert_eq!(o.sources, ["Đơn hàng", "Báo giá"]);
}

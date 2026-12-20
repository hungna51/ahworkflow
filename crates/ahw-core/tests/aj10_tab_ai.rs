//! G17 A10 (item 24): the order window reads the plugin's `tab` declaration.

use std::path::Path;

use ahw_core::order_window::parse_doc;
use serde_json::{Value, json};

fn doc(tab: Value) -> Value {
    json!({
        "don": { "id": "7", "ma": "AB-7" },
        "form": { "groups": [] },
        "quyen": { "sua": true },
        "tab": tab
    })
}

#[test]
fn aj_10_01_the_ai_tab_is_read_with_its_ma_don() {
    let v = doc(
        json!([{ "ten": "ai", "nhan": "AI", "khung": "job", "sau": "chat", "ma_don": "AB-7" }]),
    );
    let d = parse_doc(&v, Path::new(".")).unwrap();
    assert_eq!(d.tabs.len(), 1);
    let t = &d.tabs[0];
    assert_eq!(
        (
            t.name.as_str(),
            t.label.as_str(),
            t.frame.as_str(),
            t.ma_don.as_str()
        ),
        ("ai", "AI", "job", "AB-7")
    );
}

#[test]
fn aj_10_02_no_tab_key_no_tabs_and_a_missing_ma_don_is_the_order_code() {
    assert!(
        parse_doc(&doc(Value::Null), Path::new("."))
            .unwrap()
            .tabs
            .is_empty()
    );
    let v = doc(json!([{ "ten": "ai", "nhan": "AI", "khung": "job" }, { "nhan": "x" }]));
    let d = parse_doc(&v, Path::new(".")).unwrap();
    assert_eq!(d.tabs.len(), 1, "an entry with no name or frame is dropped");
    assert_eq!(d.tabs[0].ma_don, "AB-7");
}

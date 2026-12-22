//! G18d: the sheet behind the materials, in the answer of a knowledge store plugin. Invented data.

use ahw_core::plugin_kho::{Kho, change_stdin, reads_sheet};
use serde_json::{Value, json};

fn read(v: Value) -> Kho {
    serde_json::from_value(v).unwrap()
}

#[test]
fn the_state_of_the_sheet_is_read() {
    let k = read(json!({
        "ban": 3,
        "bang": { "link": "https://docs.google.com/spreadsheets/d/x/edit", "luc": 20, "luc_duoc": 10,
                  "loi": "không có mạng", "mat": null, "bo_qua": ["SS41"] },
        "vat_lieu": [{ "ten": "A", "nguon": "bang" }, { "ten": "B", "nguon": "bang_cu" }, { "ten": "C", "nguon": "nguoi" }]
    }));
    let s = k.bang.unwrap();
    assert_eq!((s.luc, s.luc_duoc, s.mat), (20, Some(10), None));
    assert_eq!(
        (s.loi.as_deref(), s.bo_qua.len()),
        (Some("không có mạng"), 1)
    );
    let marks: Vec<_> = (k.vat_lieu.iter())
        .map(|m| (m.from_sheet(), m.left_sheet()))
        .collect();
    assert_eq!(marks, [(true, false), (false, true), (false, false)]);
}

#[test]
fn a_store_without_a_sheet_and_an_older_store_are_read() {
    assert_eq!(read(json!({ "bang": null })).bang, None);
    let k = read(json!({ "vat_lieu": [{ "ten": "A" }] }));
    assert!(k.bang.is_none() && !k.vat_lieu[0].from_sheet());
}

#[test]
fn only_the_update_from_the_sheet_waits_longer() {
    let of = |what: &str| reads_sheet(&change_stdin("tu-vung", json!({ "hanh_dong": what }), None));
    assert!(of("cap-nhat-bang"));
    assert!(!of("sua"));
    assert!(!reads_sheet(&json!({ "tra": {} })));
}

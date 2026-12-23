//! G18f: groups of companies in the answer of a knowledge store plugin. Invented data.

use ahw_core::plugin_kho::Kho;
use serde_json::{Value, json};

fn read(v: Value) -> Kho {
    serde_json::from_value(v).unwrap()
}

fn kho() -> Kho {
    read(json!({
        "cong_ty": [
            { "ten": "丘工業", "id_nhom": null },
            { "ten": "港鋼材 東浜", "id_nhom": 3 },
            { "ten": "空機械", "cap_1": "港鋼材 東浜", "id_nhom": 3, "qua": ["港鋼材 東浜", "港鋼材 西浜"] },
            { "ten": "港鋼材 西浜", "id_nhom": 3 },
            { "ten": "空機械", "cap_1": "丘工業" }],
        "nhom_ct": [{ "id": 3, "ten": "港鋼材", "am": "MINATO", "phan_chung": "港鋼材",
            "thanh_vien": ["港鋼材 東浜", "港鋼材 西浜"], "so_don": 5, "chua_ro": 1,
            "quy_chuan": [{ "id": 9, "nhom": "uon", "noi_dung": "x", "can_cu": "y" }] }],
        "cho_nhom": {
            "don": [{ "id": 7, "ma": "900100", "khach": "MINATO", "id_nhom": 3, "sau": true }],
            "cong_ty": [{ "ten": "港鋼材工業", "id_nhom": 3, "sau": false }] } }))
}

fn names<'a>(it: impl Iterator<Item = &'a ahw_core::plugin_kho::Company>) -> Vec<&'a str> {
    it.map(|c| c.ten.as_str()).collect()
}

#[test]
fn a_group_has_its_branches_then_who_orders_through_it() {
    let k = kho();
    let g = k.group("nhom:3").unwrap();
    assert_eq!(g.row(), "nhom:3");
    assert_eq!(names(k.members(g)), ["港鋼材 東浜", "港鋼材 西浜"]);
    assert_eq!(names(k.through(g)), ["空機械"]);
    let own = k.company("港鋼材 西浜").unwrap();
    assert_eq!(k.group_of(own).map(|g| g.id), Some(3));
    assert!(k.group_of(k.company("丘工業").unwrap()).is_none());
    assert!(k.group("港鋼材").is_none() && k.group("nhom:4").is_none());
}

/// KT-F3: one company, whichever branch it orders through.
#[test]
fn a_level_2_is_under_every_branch_it_orders_through() {
    let k = kho();
    let under = |ten: &str| names(k.under(k.company(ten).unwrap())).len();
    assert_eq!((under("港鋼材 東浜"), under("港鋼材 西浜")), (1, 1));
    assert_eq!(under("丘工業"), 1);
}

#[test]
fn what_waits_is_read_and_an_older_store_has_none() {
    let k = kho();
    let (d, c) = (&k.cho_nhom.don[0], &k.cho_nhom.cong_ty[0]);
    assert_eq!((d.id, d.ma.as_str(), d.sau), (7, "900100", true));
    assert_eq!((c.ten.as_str(), c.id_nhom, c.sau), ("港鋼材工業", 3, false));
    let old = read(json!({ "cong_ty": [{ "ten": "A" }] }));
    assert!(old.nhom_ct.is_empty() && old.cho_nhom.don.is_empty());
}

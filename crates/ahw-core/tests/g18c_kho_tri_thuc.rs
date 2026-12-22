//! G18c: a plugin's knowledge store screen, read from its answer. Invented data.

use ahw_core::plugin_kho::{Kho, change_stdin, company, fold, is_kho_command};
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{TabBody, run_screen};
use serde_json::{Value, json};
use std::time::Duration;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn read(v: &Value) -> Result<Kho, String> {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("view.json"), v.to_string()).unwrap();
    let cmd = [PLUGIN, "tab-file", "view.json"].map(str::to_owned);
    let env = ProcessEnv::default();
    let limit = Duration::from_secs(20);
    let s = run_screen(d.path(), &cmd, &json!({}), &env, limit).map_err(|e| e.to_string())?;
    match s.view.body {
        TabBody::Kho(k) => Ok(*k),
        other => panic!("{other:?}"),
    }
}

fn sample() -> Value {
    json!({
        "view": "kho_tri_thuc", "ban": 12,
        "tu_la": [{ "cach_viet": "SUS304 No1", "so_tam": 41, "don_vi_du": ["900112"] }],
        "vat_lieu": [{ "ten": "SUS304 No.1", "mac": "SUS304", "loai": null, "do_day": "3 4",
                       "nguon": "catalog", "bi_danh": ["SUS304 No,1"], "so_tam": 9 }],
        "cong_ty": [
            { "ten": "Khách A", "cap_1": null, "gop": [], "so_don": 3, "quy_chuan": [
                { "id": 1, "nhom": "uon", "noi_dung": "x", "can_cu": "đơn 900112", "ngay": "2026-12-01", "may": "m" }] },
            { "ten": "Cuối", "cap_1": "Khách A", "gop": [], "so_don": 1, "quy_chuan": [] },
            { "ten": "Khách B", "cap_1": null, "gop": ["Khách B (株)"], "so_don": 0, "quy_chuan": [] },
            { "ten": "Cuối", "cap_1": "Khách B", "gop": [], "so_don": 0, "quy_chuan": [] }],
        "quan_he": [{ "id_don": 7, "ma": "900208", "ten_tam": "", "ma_goc": "900112", "ten_tam_goc": "",
                      "id_goc": null, "loai": "lap_lai", "trang_thai": "may_doc", "tinh_trang_goc": "co",
                      "may": null, "luc": null, "chu_y": null }],
        "lich_su": [{ "ban": 12, "luc": "2026-12-22T00:14:00Z", "may": "may-01", "viec": "thêm" }],
        "tam": null, "loi": null, "xong": null
    })
}

#[test]
fn the_answer_is_read_and_levels_are_kept_apart() {
    let k = read(&sample()).unwrap();
    assert_eq!((k.ban, k.tam.is_none()), (12, true));
    let ids: Vec<_> = k.cong_ty.iter().map(|c| c.id()).collect();
    assert_eq!(
        ids,
        ["Khách A", "Khách A › Cuối", "Khách B", "Khách B › Cuối"]
    );
    let (a, end) = (&k.cong_ty[0], &k.cong_ty[1]);
    assert_eq!(k.under(a).count(), 1);
    assert_eq!(k.under(end).count(), 0);
    assert_eq!(k.above(end).unwrap().quy_chuan.len(), 1);
    // The other "Cuối" is under another customer, so it is no peer of this one's children.
    assert_eq!(k.peer(end, "cuối").unwrap().id(), "Khách A › Cuối");
    assert!(k.peer(end, "Khách B").is_none());
    assert_eq!(k.peer(a, "khách b").unwrap().ten, "Khách B");
    assert_eq!(end.peer("X"), json!({ "ten": "X", "cap_1": "Khách A" }));
    assert_eq!(company("X", None), json!({ "ten": "X" }));
    assert_eq!(k.lich_su[0].at_ms(), Some(1_797_898_440_000));
}

#[test]
fn a_material_is_found_by_name_or_other_spelling_however_it_is_typed() {
    let k = read(&sample()).unwrap();
    for w in ["sus304  no.1", "ＳＵＳ304　No.1", "SUS304 No,1"] {
        assert_eq!(k.material(w).map(|m| m.so_tam), Some(9), "{w}");
    }
    assert!(k.material("SUS304 No1").is_none());
    assert_eq!(fold("  Ａ  b "), "a b");
}

#[test]
fn a_wrong_shape_is_an_error_and_the_view_is_no_section() {
    let mut v = sample();
    v["cong_ty"] = json!("x");
    assert!(read(&v).is_err());
    let nested = json!({ "view": "sections", "sections": [sample()] });
    assert!(read(&nested).is_err());
    let c = |w: &str| w.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert!(is_kho_command(&c("ohta-plugin.exe tab kho-tri-thuc")));
    assert!(!is_kho_command(&c("ohta-plugin.exe tab don")));
    let s = change_stdin("cong-ty", json!({ "hanh_dong": "them" }), None);
    assert_eq!(s["lenh"]["cong_cu"], "cong-ty");
}

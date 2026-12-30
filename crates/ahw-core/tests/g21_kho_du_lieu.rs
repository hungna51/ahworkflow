//! G21: what the tab "Kho dữ liệu" asks the store and how it reads the answers. Every order, name and
//! number here is invented.

use ahw_core::plugin_kho_dl::{
    Branch, Counts, Map, Records, Similar, Tables, ask, cell, got, is_code, is_data_command, mark,
    month_words, order_args, plate_args, shown,
};
use ahw_core::plugin_kho_du::Detail;
use ahw_core::plugin_settings::ProcessEnv;
use ahw_core::plugin_tab::{TabBody, run_screen};
use serde_json::{Value, json};
use std::time::Duration;

const PLUGIN: &str = env!("CARGO_BIN_EXE_ahw-test-plugin");

fn read<T: serde::de::DeserializeOwned>(v: Value) -> T {
    serde_json::from_value(v).unwrap()
}

#[test]
fn the_view_of_the_data_store_is_read_like_that_of_the_knowledge_store() {
    let out =
        json!({ "view": "kho_du_lieu", "loi": "Đơn đã chốt rồi.", "hoi": { "a": { "tong": 3 } } });
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("view.json"), out.to_string()).unwrap();
    let cmd = [PLUGIN, "tab-file", "view.json"].map(str::to_owned);
    let env = ProcessEnv::default();
    let screen = run_screen(d.path(), &cmd, &json!({}), &env, Duration::from_secs(20)).unwrap();
    let TabBody::Kho(k) = screen.view.body else {
        panic!("{:?}", screen.view.body)
    };
    assert_eq!(k.loi.as_deref(), Some("Đơn đã chốt rồi."));
    assert_eq!(k.hoi.unwrap()["a"]["tong"], 3);
    let c = |s: &str| s.split(' ').map(str::to_owned).collect::<Vec<_>>();
    assert!(is_data_command(&c("ohta-plugin.exe tab kho-du-lieu")));
    assert!(!is_data_command(&c("ohta-plugin.exe tab kho-tri-thuc")));
}

/// A store of 21 000 orders sent more than the 8 MB a tab could print, and the whole screen was lost.
#[test]
fn a_map_of_every_record_a_store_may_send_is_read() {
    let points: Vec<Value> = (0..150_000)
        .map(|i| {
            json!({ "id": format!("trang|{i}|1-Bản vẽ khách/{i}.pdf#1"), "ten": format!("{i}.pdf"),
                "nhom": i % 16, "noi": "SUS304", "o": [-100, i % 100, 100] })
        })
        .collect();
    let out = json!({ "view": "kho_du_lieu", "hoi": { "a": { "tong": 150_000, "diem": points } } });
    let out = out.to_string();
    assert!(out.len() > 15 << 20, "{}", out.len());
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("view.json"), out).unwrap();
    let cmd = [PLUGIN, "tab-file", "view.json"].map(str::to_owned);
    let env = ProcessEnv::default();
    let screen = run_screen(d.path(), &cmd, &json!({}), &env, Duration::from_secs(20)).unwrap();
    let TabBody::Kho(k) = screen.view.body else {
        panic!("not the store")
    };
    let m: Map = read(k.hoi.unwrap()["a"].clone());
    assert_eq!(m.diem.len(), 150_000);
}

#[test]
fn two_questions_with_other_arguments_have_other_names() {
    let a = ask("kho-don", json!({ "hanh_dong": "xem", "id": 7 }));
    let b = ask("kho-don", json!({ "hanh_dong": "xem", "id": 8 }));
    assert_ne!(a["khoa"], b["khoa"]);
    assert_eq!(a, ask("kho-don", json!({ "hanh_dong": "xem", "id": 7 })));
    let mut data = serde_json::Map::new();
    data.insert(a["khoa"].as_str().unwrap().into(), json!({ "tong": 5 }));
    assert_eq!(got::<Value>(&data, &a).unwrap()["tong"], 5);
    assert_eq!(got::<Value>(&data, &b), None);
}

#[test]
fn each_branch_asks_for_its_own_orders() {
    let of = |b: Branch| order_args(&b, "", 0);
    assert_eq!(
        of(Branch::All),
        json!({ "hanh_dong": "ds", "gioi_han": 60, "tu": 0 })
    );
    assert_eq!(of(Branch::Look)["can_xem"], true);
    assert_eq!(of(Branch::Open)["chua_chot"], true);
    assert_eq!(
        of(Branch::Month(Some("2026-12".into())))["thang"],
        "2026-12"
    );
    assert_eq!(of(Branch::Month(None))["thang"], "khong");
    assert_eq!(of(Branch::Firm(Some("Khách A".into())))["khach"], "Khách A");
    assert_eq!(of(Branch::Firm(None))["khach"], "khong");
    let sub = of(Branch::Sub("Khách A".into(), "Cuối 1".into()));
    assert_eq!(
        (&sub["khach"], &sub["khach_2"]),
        (&json!("Khách A"), &json!("Cuối 1"))
    );
    let page = order_args(&Branch::All, "  9003 ", 2);
    assert_eq!((&page["tim"], &page["tu"]), (&json!("9003"), &json!(120)));
}

fn counts(months: Value) -> Counts {
    read(
        json!({ "tong": 9, "can_xem": 2, "chua_chot": 3, "thang": months,
        "cong_ty": [{ "ten": "Khách A", "so": 5, "con": [{ "ten": "Cuối 1", "so": 2 }] }, { "ten": null, "so": 4, "con": [] }] }),
    )
}

#[test]
fn a_branch_shows_how_many_orders_it_has() {
    let c = counts(json!([{ "thang": "2026-12", "so": 6 }, { "thang": null, "so": 3 }]));
    let of = |b| c.of(&b);
    assert_eq!(of(Branch::All), 9);
    assert_eq!(of(Branch::Look), 2);
    assert_eq!(of(Branch::Open), 3);
    assert_eq!(of(Branch::Month(Some("2026-12".into()))), 6);
    assert_eq!(of(Branch::Month(None)), 3);
    assert_eq!(of(Branch::Firm(Some("Khách A".into()))), 5);
    assert_eq!(of(Branch::Sub("Khách A".into(), "Cuối 1".into())), 2);
    assert_eq!(of(Branch::Firm(None)), 4);
    assert_eq!(month_words("2026-12"), "12/2026");
}

#[test]
fn months_are_grouped_by_year_only_from_two_years_on() {
    let one = counts(json!([{ "thang": "2026-12", "so": 6 }, { "thang": "2026-11", "so": 3 }]));
    assert!(one.years().is_empty());
    let two = counts(
        json!([{ "thang": "2027-01", "so": 1 }, { "thang": "2026-12", "so": 6 }, { "thang": "2026-11", "so": 2 }, { "thang": null, "so": 9 }]),
    );
    assert_eq!(
        two.years(),
        [("2027".to_owned(), 1), ("2026".to_owned(), 8)]
    );
}

#[test]
fn plates_are_asked_only_with_numbers_the_store_can_read() {
    let a = plate_args(" SUS304 ", "1,5", "", "Khách").unwrap();
    assert_eq!(
        a,
        json!({ "hanh_dong": "tim-tam", "vat_lieu": "SUS304", "khach": "Khách", "day_tu": 1.5, "gioi_han": 100 })
    );
    assert_eq!(plate_args("", "dày", "", ""), None);
}

#[test]
fn the_words_looked_for_are_marked_whatever_their_case() {
    let of = |s: &str, f: &str| {
        mark(s, f)
            .into_iter()
            .map(|(on, w)| if on { format!("[{w}]") } else { w })
            .collect::<String>()
    };
    assert_eq!(of("Bẻ khuôn V8 rồi v8", "v8"), "Bẻ khuôn [V8] rồi [v8]");
    assert_eq!(
        of("có cần スリット không", "スリット"),
        "có cần [スリット] không"
    );
    assert_eq!(of("ĐÃ XONG", "đã"), "[ĐÃ] XONG");
    assert_eq!(of("không có gì", "V8"), "không có gì");
    assert_eq!(of("không có gì", "  "), "không có gì");
}

#[test]
fn cells_are_written_for_a_person() {
    assert_eq!(cell("so_luong", &json!(12345)), "12.345");
    assert_eq!(cell("x", &json!(1234.5)), "1.234,5");
    // A number that names something is not a quantity.
    assert_eq!(cell("id_don", &json!(12345)), "12345");
    assert_eq!(cell("id", &json!(12345)), "12345");
    assert_eq!(cell("da_chot", &json!(true)), "có");
    assert_eq!(cell("da_chot", &json!(false)), "không");
    assert_eq!(cell("ten", &Value::Null), "");
    assert_eq!(shown(&json!(0.914)), "0,91");
    assert_eq!(shown(&Value::Null), "");
}

#[test]
fn tables_say_what_they_are_linked_to() {
    let t: Tables = read(
        json!({ "bang": [{ "bang": "don", "ten": "Đơn", "nhom": "don", "so_dong": 3 }],
        "noi": [{ "tu": "tam", "cot": "id_don", "den": "don", "cot_den": "id" }] }),
    );
    assert_eq!(t.rows("don"), Some(3));
    assert_eq!(t.rows("tam"), None);
    assert!(t.linked("tam", "don"));
    assert!(!t.linked("don", "tam"));
}

#[test]
fn a_dxf_stands_beside_the_file_it_was_made_from() {
    let d: Detail = read(json!({
        "don": { "id": 7, "ma": "900001", "chu_y": "không để vết kẹp", "chua_doi": [{ "phan": "1-Bản vẽ khách", "ten": "b.jww", "ly_do": "lệch kích thước" }] },
        "tep": [{ "phan": "1-Bản vẽ khách", "ten": "a.dwg", "doi_tu": null },
            { "phan": "1-Bản vẽ khách", "ten": "a.dwg.dxf", "duong_dan": "D:\\x\\a.dwg.dxf", "doi_tu": "a.dwg" },
            { "phan": "1-Bản vẽ khách", "ten": "b.jww" }],
        "lien_quan": { "goc": [{ "id": null, "ma": "900000", "so_tam": 2 }], "sau": [] }
    }));
    assert_eq!(d.dxf_of(&d.tep[0]).unwrap().ten, "a.dwg.dxf");
    assert_eq!(d.dxf_of(&d.tep[2]), None);
    assert_eq!(d.not_done(&d.tep[2]), Some("lệch kích thước"));
    assert_eq!(d.not_done(&d.tep[0]), None);
    assert!(d.lien_quan.goc[0].id.is_null());
}

#[test]
fn an_order_code_is_told_from_a_description() {
    for s in ["900379", " 900379-2 ", "D-DON-0007/trang/1"] {
        assert!(is_code(s), "{s}");
    }
    for s in ["SUS304", "tấm tròn dày 2", "12", ""] {
        assert!(!is_code(s), "{s}");
    }
}

#[test]
fn a_result_says_why_it_is_alike() {
    let s: Similar = read(
        json!({ "ban_ghi": { "id": "x", "do_day": 1.0, "vat_lieu": "SPCC" }, "diem": 0.873,
        "vi_sao": { "hinh": 0.914, "chu": 0.87, "hinh_hoc": null, "vat_lieu": 1, "do_day": 1, "kho": 0.5 }, "doi_xung": true }),
    );
    assert_eq!(s.percent(), 87);
    assert_eq!(
        s.why(&json!(1)),
        "hình 0,91 · chữ 0,87 · cùng vật liệu · dày 1 · khổ 0,50 · đối xứng"
    );
    let other: Similar = read(
        json!({ "ban_ghi": { "do_day": 15 }, "diem": 0.4, "vi_sao": { "vat_lieu": 0, "do_day": 0.1 } }),
    );
    assert_eq!(other.why(&json!(1.5)), "khác vật liệu · dày 1,5 và 15");
}

#[test]
fn the_map_counts_its_lines_groups_and_what_hangs_on_a_large_point() {
    let m: Map = read(json!({ "tong": 400,
        "diem": [{ "id": "a", "ten": "900001", "nhom": "Tròn", "noi": "SPCC" }, { "id": "b", "ten": "900002", "nhom": 1, "noi": "SPCC" }, { "id": "c", "ten": "900003", "nhom": null, "noi": null }],
        "canh": [{ "a": 0, "b": 1, "loai": "giong" }], "nhom": [{ "ten": "Tròn", "so": 1 }, { "ten": "Chữ L", "so": 1 }] }));
    // A group is named or numbered.
    assert_eq!(
        [0, 1, 2].map(|i| m.group(&m.diem[i])),
        [Some(0), Some(1), None]
    );
    assert_eq!(m.hubs(), ["SPCC"]);
    assert_eq!((m.points(), m.lines()), (4, 3));
    assert_eq!(
        m.hangs_on("SPCC"),
        (2, vec![("Tròn".to_owned(), 1), ("Chữ L".to_owned(), 1)])
    );
}

#[test]
fn records_keep_what_the_store_does_not_know_empty() {
    let r: Records = read(
        json!({ "tong": 1, "ban_ghi": [{ "id": "D-DON-0007/trang/1", "id_don": 7, "vat_lieu": null, "anh": null, "stt": null }] }),
    );
    assert_eq!(r.ban_ghi[0].vat_lieu, "");
    assert!(!r.ban_ghi[0].anh);
}

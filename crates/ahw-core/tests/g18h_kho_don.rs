//! G18h: the light answers of the knowledge store and what the screen sends for them. All data here
//! is invented.

use ahw_core::plugin_kho::{Done, Kho, Material};
use ahw_core::plugin_kho_du::{
    Column, Detail, OrderFile, Orders, Picture, PictureState, Price, Tables, ask_stdin, by_part,
    differences, order_args, page_words, query, typed, view_args,
};
use ahw_core::plugin_tab::{TabBody, run_screen};
use serde_json::{Value, json};

/// The answer of a fake plugin: a command that prints `v`.
fn read(v: Value) -> Kho {
    let mut all = json!({ "view": "kho_tri_thuc" });
    all.as_object_mut()
        .unwrap()
        .extend(v.as_object().unwrap().clone());
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.json"), all.to_string()).unwrap();
    let command: Vec<String> = if cfg!(windows) {
        ["cmd", "/c", "type", "a.json"].map(String::from).to_vec()
    } else {
        ["cat", "a.json"].map(String::from).to_vec()
    };
    let screen = run_screen(
        dir.path(),
        &command,
        &json!({}),
        &Default::default(),
        std::time::Duration::from_secs(30),
    )
    .unwrap();
    match screen.view.body {
        TabBody::Kho(k) => *k,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_light_answer_keeps_the_lists_of_the_screen_before_it() {
    let old = read(json!({ "ban": 3, "vat_lieu": [{ "ten": "SUS304 2B", "ho": "Inox" }] }));
    let light = read(json!({
        "loi": null, "xong": { "ban": null, "su": 8, "viec": "sửa dòng" }, "tam": null,
        "hoi": { "ds": { "bang": [] } }
    }));
    let now = light.over(old.clone());
    assert_eq!(now.ban, 3);
    assert_eq!(now.vat_lieu, old.vat_lieu);
    let done = Done {
        ban: 0,
        su: 8,
        viec: "sửa dòng".into(),
        ..Done::default()
    };
    assert_eq!(now.xong, Some(done));
    assert!(now.hoi.unwrap().contains_key("ds"));
    let words = read(json!({ "xong": { "ban": 5, "su": null, "viec": "x" }, "hoi": {} }));
    assert_eq!(words.xong.map(|d| (d.ban, d.su)), Some((5, 0)));
    // A full answer replaces everything.
    let full = read(json!({ "ban": 4 }));
    assert_eq!(full.clone().over(old), full);
}

#[test]
fn materials_carry_family_surface_and_cutting_mode_or_nothing() {
    let k = read(json!({
        "bang_tat": true,
        "vat_lieu": [{ "ten": "A", "ho": "Inox", "be_mat": "2B", "che_do_cat": null }]
    }));
    assert!(k.bang_tat);
    let want = Material {
        ten: "A".into(),
        ho: Some("Inox".into()),
        be_mat: Some("2B".into()),
        ..Material::default()
    };
    assert_eq!(k.vat_lieu[0], want);
}

#[test]
fn queries_go_by_name_and_a_change_runs_first() {
    let q = [query(
        "xem",
        "du-lieu",
        view_args("gia_thu", " a ", true, 50),
    )];
    let want = json!({ "hoi": [{ "khoa": "xem", "cong_cu": "du-lieu", "args": {
        "hanh_dong": "xem", "bang": "gia_thu", "tim": "a", "can_xac_nhan": true, "gioi_han": 50, "tu": 50 } }] });
    assert_eq!(ask_stdin(&q, None), want);
    let with = ask_stdin(&[], Some(("kho-don", json!({ "hanh_dong": "chot" }))));
    assert_eq!(
        with["lenh"],
        json!({ "cong_cu": "kho-don", "args": { "hanh_dong": "chot" } })
    );
    assert_eq!(
        order_args("", false, 0),
        json!({ "hanh_dong": "ds", "gioi_han": 50, "tu": 0 })
    );
    assert_eq!(order_args("x", true, 0)["can_xem"], json!(true));
}

#[test]
fn a_page_says_which_rows_of_how_many() {
    assert_eq!(page_words(0, 50, 231), "1–50 / 231");
    assert_eq!(page_words(200, 31, 231), "201–231 / 231");
    assert_eq!(page_words(0, 0, 0), "0 / 0");
}

#[test]
fn the_old_and_new_list_holds_only_what_differs() {
    let col = |ten: &str, nhan: &str| Column {
        ten: ten.into(),
        nhan: nhan.into(),
        kieu: "so".into(),
    };
    let columns = [col("day", "Dày"), col("gia", "Giá"), col("phi", "Phí")];
    let row = |v: Value| v.as_object().unwrap().clone();
    let old = row(json!({ "day": 3, "gia": 120, "phi": null }));
    let new = row(json!({ "gia": 135, "phi": 5 }));
    let want = [
        ("Giá".into(), "120".into(), "135".into()),
        ("Phí".into(), String::new(), "5".into()),
    ];
    assert_eq!(differences(&columns, &old, &new), want);
    assert_eq!(typed("so", " 1,5 "), Some(json!(1.5)));
    assert_eq!(typed("so", "12"), Some(json!(12)));
    assert_eq!(typed("so", ""), Some(Value::Null));
    assert_eq!(typed("so", "NaN"), None);
    assert_eq!(typed("co", "false"), Some(json!(false)));
}

#[test]
fn a_table_of_prices_or_bend_numbers_asks_before_it_writes() {
    let all: Tables = serde_json::from_value(json!({ "bang": [
        { "ten": "gia_thu", "muc": "gia" }, { "ten": "be_90", "muc": "gia_cong" },
        { "ten": "cong_doan", "muc": "gia_cong", "ghi_chu": null },
        { "ten": "be_mat", "muc": "vat_lieu" }] }))
    .unwrap();
    let asks: Vec<bool> = all.bang.iter().map(|b| b.asks_first()).collect();
    assert_eq!(asks, [true, true, false, false]);
}

#[test]
fn prices_of_a_work_read_by_their_columns() {
    let p: Price = serde_json::from_value(json!({ "nhan": "Giá thử",
        "cot": [{ "ten": "d", "nhan": "Dày", "kieu": "so" }, { "ten": "g", "nhan": "Giá", "kieu": "so" }],
        "dong": [{ "id": 1, "g": 5, "d": 3 }, { "id": 2, "d": 4, "g": null }] }))
    .unwrap();
    assert_eq!(p.lines(), ["Giá thử: Dày: 3 · Giá: 5", "Giá thử: Dày: 4"]);
}

#[test]
fn an_order_is_read_with_nulls_and_its_pictures_have_a_state() {
    let list: Orders = serde_json::from_value(json!({ "tong": 1, "don": [
        { "id": 1, "ma": "900001", "khach": null, "ngay_hoan_thanh": null, "so_tam": 2, "da_chot": false, "ghi_chu": null }] }))
    .unwrap();
    assert_eq!(list.don[0].khach, "");
    let d: Detail = serde_json::from_value(json!({
        "don": { "id": 1, "ma": "900001", "chat_thieu": ["a.png"] },
        "tam": [{ "ten": "T-1", "vat_lieu": null, "hinh": null, "cong_doan": null, "kho": null }],
        "tep": [{ "phan": "3-File gốc", "ten": "T-1.dxf", "duong_dan": "D:\\thu\\goc.dxf" },
                { "phan": "2-Từng tấm", "ten": "T-1.dxf", "duong_dan": "D:\\thu\\T-1.dxf" }]
    }))
    .unwrap();
    let picture = |v: Value| serde_json::from_value::<Picture>(v).unwrap();
    let state = |v: Value| picture(v).state();
    assert_eq!(state(json!({ "trang_thai": "da_tach" })), PictureState::Cut);
    assert_eq!(state(json!({ "trang_thai": "da_xem" })), PictureState::Seen);
    assert_eq!(
        state(json!({ "trang_thai": "chi_cat", "tep": null, "ly_do": null, "don_goc": null })),
        PictureState::CutOnly
    );
    // Only cut: the S file opens, else the A file, else nothing.
    let drawing = |kinds: &[&str]| {
        let tep: Vec<Value> = (kinds.iter())
            .map(|k| json!({ "phan": "3-File gốc", "loai": k, "duong_dan": k }))
            .collect();
        let d: Detail = serde_json::from_value(json!({ "tep": tep })).unwrap();
        d.cut_drawing()
    };
    assert_eq!(drawing(&["dxf_a", "dxf_s"]), Some(('S', "dxf_s".into())));
    assert_eq!(drawing(&["dxf_a"]), Some(('A', "dxf_a".into())));
    assert_eq!(drawing(&["pdf"]), None);
    assert_eq!(
        state(json!({ "trang_thai": "can_xem", "ly_do": "lệch" })),
        PictureState::Look("lệch".into())
    );
    assert_eq!(
        state(json!({ "trang_thai": "can_xem", "don_goc": "900000" })),
        PictureState::From("900000".into())
    );
    let path = d.picture_path(&picture(json!({ "tep": "T-1.dxf" })));
    assert_eq!(path.as_deref(), Some("D:\\thu\\T-1.dxf"));
    assert_eq!(d.picture_path(&picture(json!({ "tep": "khac.dxf" }))), None);
}

#[test]
fn files_are_grouped_by_their_folder_part_in_order() {
    let file = |phan: &str| OrderFile {
        phan: phan.into(),
        ..OrderFile::default()
    };
    let files = [file("5-Bản cũ"), file("la"), file("1"), file("5-Bản cũ")];
    let got: Vec<(String, usize)> = (by_part(&files).into_iter())
        .map(|(h, all)| (h, all.len()))
        .collect();
    let want = [("1-Bản vẽ khách", 1), ("5-Bản cũ", 2), ("la", 1)];
    assert_eq!(got, want.map(|(h, n)| (h.to_owned(), n)));
}

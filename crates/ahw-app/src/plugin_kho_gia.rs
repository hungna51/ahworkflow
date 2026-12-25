//! G18i articles 5 and 6: the kinds of price, the numbers a person sets, and the price of a plate.

use ahw_core::plugin_kho_du::{PLATE_PRICES, PRICE_NUMBERS, Row, Table, text};
use dioxus::prelude::*;

use crate::plugin_kho::NOTE;
use crate::strings::t;

/// A cell of a table. An empty price is said: nobody may take it for zero.
pub(crate) fn cell(table: &str, column: &str, row: &Row) -> Element {
    let of = |k: &str| row.get(k).map(text).unwrap_or_default();
    let empty = of(column).is_empty();
    let words = match (table, column) {
        (PRICE_NUMBERS, "gia_tri") if empty => t("kho.no_number"),
        (PLATE_PRICES, "gia_tam") if empty => t("kho.price_none"),
        // An old order does not say how it was priced.
        (PLATE_PRICES, "nguon_gia") if empty => t("kho.source_unknown"),
        ("tam_hinh", "trang_thai_hinh") => match of(column).as_str() {
            "da_tach" => t("kho.cut_done"),
            "can_xem" => t("kho.need_look"),
            "da_xem" => t("kho.seen"),
            "chi_cat" => t("kho.cut_only"),
            "lap_lai" => t("kho.repeat_plate"),
            _ => return rsx! { {of(column)} },
        },
        _ => return rsx! { {of(column)} },
    };
    if !empty {
        return rsx! { {words} };
    }
    let why = of("ly_do");
    rsx! {
        span { class: NOTE, {words} }
        if column == "gia_tam" && !why.is_empty() {
            span { class: format!("block {NOTE}"), {why} }
        }
    }
}

/// The columns no price is made of, in one line.
pub(crate) fn not_counted(table: &Table) -> Option<String> {
    let all: Vec<&str> = (table.cot.iter())
        .filter(|c| !table.is_counted(&c.ten))
        .map(|c| c.nhan.as_str())
        .collect();
    (!all.is_empty()).then(|| format!("{}: {}.", t("kho.not_counted"), all.join(", ")))
}

#[cfg(test)]
pub(crate) mod tests {
    use crate::a11y::assert_controls_named;
    use crate::hands::Page;
    use crate::plugin_kho::KhoScreen;
    use crate::plugin_kho_bang::{Group, KhoData, RowPanel, Side};
    use crate::plugin_kho_muc::tests::{data, kho};
    use crate::plugin_kho_muc::{
        Facts, Nav, Place, Sec, Sheet, Spot, branches, items, scope, sheets, total,
    };
    use crate::plugin_tab::{Run, Target};
    use crate::strings::t;
    use ahw_core::format::{DateFormat, Display};
    use ahw_core::plugin_kho::Kho;
    use ahw_core::plugin_kho_du::{Row, Table, Tables};
    use dioxus::prelude::*;
    use serde_json::{Map, Value, json};
    use std::cell::Cell;

    pub(crate) const NINE: [(&str, &str); 9] = [
        ("gia_vat_lieu", "Giá vật liệu"),
        ("gia_he_so_vl", "Hệ số vật liệu"),
        ("gia_he_so_be", "Hệ số bẻ"),
        ("gia_he_so_cuon", "Hệ số cuộn"),
        ("gia_he_so_gia_cong", "Hệ số gia công"),
        ("gia_he_so_pitchi", "Hệ số pitchi, kakumaru"),
        ("gia_cai_dat", "Cài đặt giá"),
        ("gia_cong_ty", "Hệ số theo công ty"),
        ("gia_cong_ty_dac_biet", "Công ty giá riêng"),
    ];

    /// A store that knows the kinds of price (K8), with invented rows.
    pub(crate) fn priced() -> Map<String, Value> {
        let col = |ten: &str, nhan: &str| json!({ "ten": ten, "nhan": nhan, "kieu": "chu" });
        let num = |ten: &str, nhan: &str| json!({ "ten": ten, "nhan": nhan, "kieu": "so" });
        let mut all = data();
        let tables = all["ds"]["bang"].as_array_mut().unwrap();
        tables.retain(|b| b["muc"] != "gia");
        for (ten, nhan) in NINE {
            tables.push(
                json!({ "ten": ten, "nhan": nhan, "muc": "gia", "so_dong": 0,
                "cot": [col("ten", "Loại"), num("don_gia", "Đơn giá"), num("uu_dai", "Ưu đãi")] }),
            );
        }
        let kinds = json!([
            col("ten", "Tên"),
            col("nhanh", "Nhánh"),
            col("nhom", "Nhóm"),
            col("goi_khac", "Gọi khác"),
            col("nghia", "Nghĩa"),
            col("khong_nham", "Không nhầm với"),
            col("don_vi", "Đơn vị"),
            col("so_o_bang", "Số ở bảng"),
            col("cong_doan", "Công đoạn"),
            col("dung_gia", "Dùng đơn giá"),
            col("nhan_voi", "Nhân với")
        ]);
        tables.push(json!({ "ten": "phan_loai_gia", "nhan": "Phân loại giá", "muc": "gia", "so_dong": 3, "cot": kinds }));
        let numbers = json!([
            col("ten", "Tên"),
            num("gia_tri", "Giá trị"),
            col("don_vi", "Đơn vị"),
            col("nhanh", "Nhánh"),
            col("dung_khi", "Dùng khi"),
            col("nguon", "Nguồn"),
            col("ngay_chot", "Ngày chốt")
        ]);
        tables.push(json!({ "ten": "du_kien_gia", "nhan": "Dữ kiện giá", "muc": "gia", "so_dong": 16, "cot": numbers }));
        all.insert("rows:phan_loai_gia:0".into(), json!({ "dong": [
            { "id": 8, "ma_id": "T-PLG-0008", "ten": "Chưa rõ nguồn", "nhanh": "Giá lấy từ đâu", "nhom": null },
            { "id": 30, "ma_id": "T-PLG-0030", "ten": "Bẻ", "nhanh": "Thành phần tiền", "nhom": "Tạo hình", "cong_doan": "Bẻ" },
            { "id": 31, "ma_id": "T-PLG-0031", "ten": "Cắt laser", "nhanh": "Thành phần tiền", "nhom": null }] }));
        let caps = all["bon-cap"]["cap"].as_array_mut().unwrap();
        let first = caps[0]["bang"].as_array_mut().unwrap();
        first.push(json!({ "ten": "phan_loai_gia", "ma": "T-PLG", "so_dong": 3 }));
        let facts = caps[1]["bang"].as_array_mut().unwrap();
        facts.push(json!({ "ten": "tam", "ma": "D-TAM", "so_dong": 1234 }));
        // The store counts only the plates that say how they were priced.
        facts.push(json!({ "ten": "gia_tam", "ma": "D-GT", "so_dong": 5 }));
        all
    }

    fn nav() -> String {
        fn app() -> Element {
            let on_go = use_callback(|_: Place| {});
            rsx! { Nav { place: Place::new(Sec::Prices, Spot::Main), kho: kho(), facts: Facts::read(&priced()), on_go } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// G18i 6.1: the branches of the kinds of price, then the nine tables, the numbers a person sets
    /// and the price of a plate, in this order.
    #[test]
    fn the_tree_of_the_prices_has_the_branches_and_then_the_tables() {
        let h = nav();
        assert_controls_named(&h);
        let mut want = vec!["Bảng giá", "Giá lấy từ đâu", "Thành phần tiền"];
        want.extend(NINE.map(|b| b.1));
        want.extend(["Dữ kiện giá", "Giá của tấm"]);
        let at: Vec<Option<usize>> = want
            .iter()
            .map(|w| h.find(&format!("{w}</span>")))
            .collect();
        assert!(at.iter().all(Option::is_some), "{at:?} {h}");
        assert!(at.is_sorted(), "{at:?} {h}");
        // Every plate has a line there, also one nobody said anything about.
        assert!(
            h.ends_with("1.234</span></button></div></div></nav>"),
            "{h}"
        );
    }

    #[test]
    fn the_kinds_of_price_are_the_records_of_the_prices() {
        let (kho, facts) = (kho(), Facts::read(&priced()));
        let all = items(Sec::Prices, &kho, &facts, "");
        assert_eq!(all.len(), 3);
        let tree = branches(Sec::Prices, &all, &facts);
        let got: Vec<_> = tree.iter().map(|b| (b.name.as_str(), b.count)).collect();
        assert_eq!(got, [("Giá lấy từ đâu", 1), ("Thành phần tiền", 2)]);
        assert_eq!(all[1].note, "Tạo hình");
        assert_eq!(total(Sec::Prices, &kho, &facts), Some(3));
        let main = Place::new(Sec::Prices, Spot::Main);
        assert_eq!(main.sheet(&facts), None);
        assert_eq!(main.table(&facts).as_deref(), Some("phan_loai_gia"));
        let [_, out] = scope(&main, &facts).unwrap();
        assert!(out.contains("số tiền"), "{out}");
        assert!(!sheets(Sec::Prices, &facts).contains(&Sheet::Data("phan_loai_gia".into())));
        // An older store has no kinds: the section is its first table, as before.
        let old = Facts::read(&data());
        assert_eq!(main.sheet(&old), Some(Sheet::Data("gia_vat_lieu".into())));
    }

    fn table_of(name: &str) -> Table {
        let all: Tables = serde_json::from_value(priced()["ds"].clone()).unwrap();
        all.bang.into_iter().find(|b| b.ten == name).unwrap()
    }

    fn row(v: Value) -> Row {
        v.as_object().unwrap().clone()
    }

    /// G18i 5.3 and 6.3: the wide tables have the columns of the spec, the numbers no price is made of
    /// are named, and a store without the kinds of price is asked for nothing it does not know.
    #[test]
    fn the_columns_are_those_of_the_spec_and_an_older_store_is_left_as_it_was() {
        let heads = |name: &str| {
            let all = table_of(name).wide();
            all.into_iter().map(|c| c.nhan).collect::<Vec<_>>()
        };
        assert_eq!(
            heads("phan_loai_gia").join(", "),
            "Tên chuẩn, Nhánh, Nhóm, Gọi khác, Nghĩa, Không nhầm với, Đơn vị, Số ở bảng, Công đoạn"
        );
        assert_eq!(
            heads("gia_tam").join(", "),
            "Đơn, Tấm, Nguồn giá, Ai cấp vật liệu, Khoản tiền, Giá tấm"
        );
        assert!(table_of("gia_tam").read_only() && !table_of("du_kien_gia").read_only());
        assert_eq!(
            super::not_counted(&table_of("gia_vat_lieu")).as_deref(),
            Some("Không dùng để tính: Ưu đãi.")
        );
        assert_eq!(super::not_counted(&table_of("gia_he_so_be")), None);
        let old: Tables = serde_json::from_value(data()["ds"].clone()).unwrap();
        assert!(old.bang.iter().all(|b| !b.so_cu && !b.read_only()));
        let price = old.bang.iter().find(|b| b.ten == "gia_cai_dat").unwrap();
        let (before, after) = (row(json!({ "ten": 1 })), row(json!({ "ten": 2 })));
        assert_eq!(
            price.change(&json!(4), &before, after),
            json!({ "hanh_dong": "sua", "bang": "gia_cai_dat", "id": 4, "dong": { "ten": 2 } })
        );
    }

    /// Zero is a price. An empty one says that it is empty and why, and one nobody explained says so.
    #[test]
    fn an_empty_price_and_a_price_of_zero_look_different() {
        let drawn = |table: &'static str, column: &'static str, v: Value| {
            #[component]
            fn Draw(table: String, column: String, row: Row) -> Element {
                super::cell(&table, &column, &row)
            }
            let (table, column) = (table.to_owned(), column.to_owned());
            let mut dom = VirtualDom::new_with_props(
                Draw,
                DrawProps {
                    table,
                    column,
                    row: row(v),
                },
            );
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        assert_eq!(drawn("gia_tam", "gia_tam", json!({ "gia_tam": 0 })), "0");
        let h = drawn(
            "gia_tam",
            "gia_tam",
            json!({ "gia_tam": null, "ly_do": "Chưa có đơn giá" }),
        );
        assert!(
            h.contains(">Để trống<") && h.contains(">Chưa có đơn giá<"),
            "{h}"
        );
        let h = drawn("gia_tam", "nguon_gia", json!({ "nguon_gia": null }));
        assert!(h.contains(">Chưa rõ nguồn<"), "{h}");
        let h = drawn("du_kien_gia", "gia_tri", json!({ "gia_tri": null }));
        assert!(h.contains(">Chưa có số<"), "{h}");
        assert_eq!(
            drawn("du_kien_gia", "gia_tri", json!({ "gia_tri": 0 })),
            "0"
        );
        // What the store calls the state of a picture is said in words.
        let state = |s: &str| {
            drawn(
                "tam_hinh",
                "trang_thai_hinh",
                json!({ "trang_thai_hinh": s }),
            )
        };
        assert_eq!(
            (state("can_xem"), state("khac")),
            (t("kho.need_look").to_owned(), "khac".to_owned())
        );
        // Other tables keep an empty cell empty.
        assert_eq!(drawn("gia_he_so_be", "he_so", json!({ "he_so": null })), "");
    }

    thread_local! {
        /// The place to open and the table to draw.
        static AT: Cell<&'static str> = const { Cell::new("") };
    }

    /// A part of the screen in front of a store whose copied tables are still empty.
    fn answered(draw: fn(Option<Kho>, u32, EventHandler<Run>) -> Element) -> Element {
        let mut kho = use_signal(kho);
        let mut rev = use_signal(|| 0u32);
        let run = use_callback(move |r: Run| {
            let Target::Query(stdin) = r.target else {
                return;
            };
            let known = priced();
            let said = (stdin["hoi"].as_array().unwrap().iter()).filter_map(|q| {
                let key = q["khoa"].as_str().unwrap();
                let v = match (key, q["args"]["bang"].as_str()) {
                    ("xem", Some("gia_tam")) => json!({ "bang": "gia_tam", "tong": 2, "dong": [
                        { "ma_id": "D-TAM-7-T-1", "don": "900112", "tam": "T-1", "nguon_gia": null, "gia_tam": 0 },
                        { "ma_id": "D-TAM-7-T-2", "don": "900112", "tam": "T-2", "nguon_gia": "Vật liệu chưa có giá", "gia_tam": null, "ly_do": "Chưa có đơn giá" }] }),
                    ("lg", Some("luat")) => json!({ "dong": [
                        { "ma": "GIA-90", "ma_id": "L-GIA-90", "mang": "GIA", "khi": "Một tấm có hai nguồn", "thi": "Chỉ nhận một", "muc": "Chặn" }] }),
                    ("xem", Some(b)) => {
                        json!({ "bang": b, "dong": [], "chua_co": "Kho chưa có bảng này: chưa chép database giá." })
                    }
                    _ => known.get(key)?.clone(),
                };
                Some((key.to_owned(), v))
            });
            let mut next = crate::plugin_kho_muc::tests::kho();
            next.hoi = Some(said.collect());
            kho.set(next);
            rev += 1;
        });
        draw(Some(kho()), rev(), run)
    }

    fn one_table(name: &'static str) -> Page {
        AT.set(name);
        Page::new(|| {
            answered(|kho, rev, run| {
                let b = table_of(AT.get());
                rsx! { KhoData { group: Group::of(&b), one: b.ten, kho, rev, disabled: false, display: Display { offset_min: 0, date: DateFormat::Dmy }, run, on_record: |_| {} } }
            })
        })
    }

    #[test]
    fn a_copied_table_says_why_it_is_empty_and_the_price_of_a_plate_is_only_seen() {
        let h = one_table("gia_vat_lieu").html();
        for words in [
            "chưa chép database giá.",
            "data-role=\"kho-them\"",
            "Không dùng để tính: Ưu đãi.",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        let h = one_table("gia_tam").html();
        assert_controls_named(&h);
        for words in [
            "Nguồn giá",
            ">Chưa rõ nguồn<",
            ">0<",
            ">Để trống<",
            "Chưa có đơn giá",
            "Chỉ xem",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
        for words in [
            "data-role=\"kho-them\"",
            t("kho.table_history"),
            "Vì sao để trống",
        ] {
            assert!(!h.contains(words), "{words}: {h}");
        }
    }

    #[test]
    fn the_prices_open_with_their_kinds_and_say_that_nothing_reads_them_yet() {
        let mut page = Page::new(|| {
            answered(|kho, rev, run| {
                rsx! { KhoScreen { title: "Kho", kho, lost: None, run, on_retry: |()| {}, disabled: false, rev } }
            })
        });
        page.press("kho-tab-gia");
        let h = page.html();
        assert_controls_named(&h);
        for words in [
            "id=\"kho-ho-so-ten\"",
            "T-PLG-0008",
            "Tên chuẩn",
            "Giá của tấm",
            t("kho.not_read"),
            // The laws of the prices hold for every kind of them.
            "Luật về giá</h3>",
            "Một tấm có hai nguồn</button>",
        ] {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    /// G18i 6.4: the record of a kind of work names the kinds of price it is counted by.
    #[test]
    fn the_diagram_of_work_and_prices_has_the_kinds_of_price_and_their_branches() {
        let got = crate::plugin_kho_so_do::tests::price_columns(&priced());
        assert_eq!(
            got,
            [
                vec!["Bẻ", "Lỗ"],
                vec!["Bẻ", "Khoan", "Taro"],
                vec!["Bẻ"],
                vec!["Thành phần tiền"]
            ]
        );
    }

    /// G18i 5.2 and GIA-17: the old and the new number are seen first, and the old one goes along.
    #[test]
    fn a_number_is_sent_with_the_old_one_after_both_were_seen() {
        fn app() -> Element {
            let mut sent = use_signal(Vec::<String>::new);
            let act = use_callback(move |(_, a): (&'static str, Value)| sent.push(a.to_string()));
            let (close, show) = (use_callback(|()| {}), use_callback(|_: Side| {}));
            let old = json!({ "id": 3, "ten": "Tỉ lệ thử", "gia_tri": 41, "don_vi": "%", "nguon": "Sổ thử", "ngay_chot": "2026-12-01" });
            rsx! {
                RowPanel { table: table_of("du_kien_gia"), row: Some(row(old)), refused: None, disabled: false, act, close, show }
                for s in sent() { output { {s} } }
            }
        }
        let mut page = Page::new(app);
        page.write("kho-c-gia_tri", "42,5");
        page.press("kho-luu");
        let h = page.html();
        let (_, asked) = h.split_once("kho-chac").expect("it asks first");
        assert!(
            asked.contains("<b>41</b>") && asked.contains("<b>42.5</b>"),
            "{h}"
        );
        assert!(!h.contains("<output>"), "{h}");
        page.press("kho-ghi");
        let h = page.html().replace("&#34;", "\"").replace("&quot;", "\"");
        let (_, sent) = h.split_once("<output>").expect("it is sent");
        let sent: Value = serde_json::from_str(sent.split_once('<').unwrap().0).unwrap();
        assert_eq!(sent["so_cu"], json!({ "gia_tri": 41 }));
        // The store wants to know where this number comes from, also when only the number changed.
        assert_eq!(
            sent["dong"],
            json!({ "gia_tri": 42.5, "nguon": "Sổ thử", "ngay_chot": "2026-12-01" })
        );
    }
}

//! G18j article 2c: what a person gives as evidence for a change, in the form the store takes it, and
//! which box a refusal of the store is about.

use chrono::NaiveDate;
use serde_json::{Value, json};

/// The tool that keeps the evidence.
pub const PROOF: &str = "bang-chung";

/// Why the store wants a person to look at a row, in its own words.
pub const LACKS: &str = "Thiếu bằng chứng";
pub const MOVED: &str = "Nguồn đã đổi";
pub const DIFFERS: &str = "Hai bằng chứng khác nhau";

/// A kind of evidence and the boxes it needs, in the order they are asked. An order also needs one
/// message (`tin`) or one file (`tep`).
const NEEDS: [(&str, &[&str]); 5] = [
    ("don", &["don", "trich"]),
    ("tep", &["tep", "tab", "dong", "ngay"]),
    ("nguoi", &["nguoi", "ngay", "tra_loi"]),
    ("web", &["dia_chi", "ngay", "trich"]),
    ("tam-thu", &["ma_tam"]),
];

/// The kinds that show something of a table: a web page only the meaning of a word, a tried plate only
/// its own bend.
pub fn kinds_of(table: &str) -> &'static [&'static str] {
    match table {
        "be_thu" => &["tam-thu"],
        "thuat_ngu" => &["don", "tep", "nguoi", "web"],
        _ => &["don", "tep", "nguoi"],
    }
}

/// What is wrong with a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Empty,
    Day,
    Address,
}

/// The boxes a kind of evidence cannot do without; `by_file`: the order's evidence is a file.
pub fn needs(kind: &str, by_file: bool) -> Vec<&'static str> {
    let mut all = (NEEDS.iter().find(|n| n.0 == kind)).map_or(vec![], |n| n.1.to_vec());
    if kind == "don" {
        all.insert(1, if by_file { "tep" } else { "tin" });
    }
    all
}

/// The evidence to send, or the first box that keeps it from being whole. `typed` gives the text of a
/// box, `by_file` says the order's evidence is a file, `order` is the store's id of the order.
pub fn evidence(
    kind: &str,
    typed: impl Fn(&str) -> String,
    by_file: bool,
    order: Option<i64>,
) -> Result<Value, (&'static str, Fault)> {
    let mut v = json!({ "loai": kind });
    for key in needs(kind, by_file) {
        let s = typed(key).trim().to_owned();
        if s.is_empty() {
            return Err((key, Fault::Empty));
        }
        if key == "ngay" && NaiveDate::parse_from_str(&s, "%Y-%m-%d").is_err() {
            return Err((key, Fault::Day));
        }
        if key == "dia_chi" && !s.starts_with("https://") {
            return Err((key, Fault::Address));
        }
        v[key] = s.into();
    }
    let picture = typed("anh").trim().to_owned();
    if kind == "tam-thu" && !picture.is_empty() {
        v["anh"] = picture.into();
    }
    if let Some(id) = order.filter(|_| kind == "don") {
        v["id_don"] = id.into();
    }
    Ok(v)
}

/// The box a refusal of the evidence is about; `loai` is the choice of its kind.
// shortcut: reads the store's sentences, until the store names the box itself.
pub fn refused_at(why: &str) -> Option<&'static str> {
    // What is missing comes as the labels of the boxes.
    const LABELS: [(&str, &str); 12] = [
        ("mã đơn", "don"),
        ("đoạn trích", "trich"),
        ("tên tệp", "tep"),
        ("tab", "tab"),
        ("dòng", "dong"),
        ("ngày chép", "ngay"),
        ("ngày xem", "ngay"),
        ("ngày", "ngay"),
        ("tên người", "nguoi"),
        ("câu trả lời", "tra_loi"),
        ("địa chỉ", "dia_chi"),
        ("mã tấm", "ma_tam"),
    ];
    const SAID: [(&str, &str); 12] = [
        ("Góc bẻ thử cần", "ma_tam"),
        ("Tấm đã bẻ thử chỉ", "loai"),
        ("Trang web chỉ", "loai"),
        ("Loại bằng chứng phải", "loai"),
        ("Ngày của bằng chứng", "ngay"),
        ("Địa chỉ trang web", "dia_chi"),
        ("Đoạn trích không có", "trich"),
        (" không có tin «", "tin"),
        (" tệp «", "tep"),
        ("cần `id_don`", "don"),
        ("trong kho không có id", "don"),
        (" có nhiều đơn", "don"),
    ];
    if let Some((_, need)) = (why.strip_prefix("Bằng chứng «")).and_then(|s| s.split_once("cần "))
    {
        let first = need.split([',', '.']).next().unwrap_or_default().trim();
        let label = LABELS.iter().find(|l| l.0 == first);
        return Some(label.map_or("tin", |l| l.1));
    }
    SAID.iter().find(|s| why.contains(s.0)).map(|s| s.1)
}

/// Adds the person who makes the change: for the trace in the history, and as the one who confirms
/// or chooses.
pub fn signed(tool: &str, mut args: Value, name: &str) -> Value {
    if tool == PROOF && matches!(args["hanh_dong"].as_str(), Some("xac-nhan" | "chon")) {
        args["nguoi"] = name.into();
    }
    args["dau_vet"] = json!({ "ai": "nguoi", "thay_mat": name });
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_kho_du::{Opens, ProofLine};

    fn filled(kind: &str, without: &str) -> Result<Value, (&'static str, Fault)> {
        let typed = |k: &str| match k {
            k if k == without => " ".to_owned(),
            "ngay" => "2026-12-24".into(),
            "dia_chi" => "https://tu-dien.test/bend".into(),
            k => format!(" {k} thử "),
        };
        evidence(kind, typed, false, Some(7))
    }

    #[test]
    fn kn_34_each_kind_is_sent_only_with_all_its_boxes() {
        for (kind, needs) in NEEDS {
            for box_ in needs {
                assert_eq!(filled(kind, box_), Err((*box_, Fault::Empty)), "{kind}");
            }
            let v = filled(kind, "").unwrap();
            assert_eq!(v["loai"], kind);
            for box_ in needs.iter().filter(|b| !["ngay", "dia_chi"].contains(b)) {
                assert_eq!(v[*box_], format!("{box_} thử"), "{kind}");
            }
        }
        // Only an order has an id, and only what the kind knows is sent.
        let v = filled("don", "").unwrap();
        assert_eq!((&v["id_don"], &v["tin"]), (&json!(7), &json!("tin thử")));
        assert!(v.get("tep").is_none() && v.get("ngay").is_none(), "{v}");
        assert!(filled("nguoi", "").unwrap().get("id_don").is_none());
        assert_eq!(filled("tam-thu", "").unwrap()["anh"], "anh thử");
        assert!(filled("tam-thu", "anh").unwrap().get("anh").is_none());
    }

    #[test]
    fn kn_34_an_order_needs_one_message_or_one_file() {
        assert_eq!(filled("don", "tin"), Err(("tin", Fault::Empty)));
        let by_file = |tep: &'static str| {
            let typed = move |k: &str| if k == "tep" { tep } else { "x" }.to_owned();
            evidence("don", typed, true, None)
        };
        assert_eq!(by_file(""), Err(("tep", Fault::Empty)));
        let v = by_file("ban-ve.pdf").unwrap();
        assert_eq!(
            v,
            json!({ "loai": "don", "don": "x", "tep": "ban-ve.pdf", "trich": "x" })
        );
    }

    #[test]
    fn a_day_and_an_address_are_looked_at_before_they_are_sent() {
        let with = |kind: &str, k0: &'static str, v0: &'static str| {
            let typed = move |k: &str| {
                match k {
                    k if k == k0 => v0,
                    "ngay" => "2026-12-24",
                    "dia_chi" => "https://a.test",
                    _ => "x",
                }
                .to_owned()
            };
            evidence(kind, typed, false, None).map(|_| ())
        };
        assert_eq!(
            with("nguoi", "ngay", "24/12/2026"),
            Err(("ngay", Fault::Day))
        );
        assert_eq!(
            with("web", "dia_chi", "a.test"),
            Err(("dia_chi", Fault::Address))
        );
        assert_eq!(with("web", "dia_chi", "https://a.test"), Ok(()));
    }

    #[test]
    fn kn_34_a_web_page_is_no_choice_for_a_bend_number() {
        assert!(kinds_of("thuat_ngu").contains(&"web"));
        for table in ["be_90", "cong_doan", "gia_vat_lieu"] {
            assert!(!kinds_of(table).contains(&"web"), "{table}");
        }
        assert_eq!(kinds_of("be_thu"), ["tam-thu"]);
    }

    /// The texts are those of the store at the head this was written for.
    #[test]
    fn a_refusal_is_shown_at_the_box_it_is_about() {
        for (why, at) in [
            ("Đơn 900112 không có tin «41».", Some("tin")),
            (
                "Đoạn trích không có trong tin 4 của đơn 900112.",
                Some("trich"),
            ),
            ("Đơn 900112 không có tệp «a.pdf».", Some("tep")),
            (
                "Đơn 900112 có nhiều tệp «a.pdf»: ghi cả tên thư mục.",
                Some("tep"),
            ),
            ("Mã 900112 có nhiều đơn: cần `id_don`.", Some("don")),
            ("Đơn 900112 trong kho không có id 7.", Some("don")),
            ("Ngày của bằng chứng phải dạng YYYY-MM-DD.", Some("ngay")),
            (
                "Địa chỉ trang web phải bắt đầu bằng https://.",
                Some("dia_chi"),
            ),
            (
                "Bằng chứng «Tệp gốc của công ty» chưa đủ: cần tab, dòng.",
                Some("tab"),
            ),
            (
                "Bằng chứng «Người xác nhận» chưa đủ: cần câu trả lời.",
                Some("tra_loi"),
            ),
            (
                "Trang web chỉ làm bằng chứng cho nghĩa của thuật ngữ, không dùng cho số gia công.",
                Some("loai"),
            ),
            (
                "Góc bẻ thử cần bằng chứng là tấm đã bẻ thử: mã tấm, và ảnh nếu có.",
                Some("ma_tam"),
            ),
            ("Không có gì thay đổi.", None),
        ] {
            assert_eq!(refused_at(why), at, "{why}");
        }
    }

    #[test]
    fn kn_33_evidence_opens_its_message_its_file_or_its_page() {
        let opens = |v: Value| {
            let line: ProofLine = serde_json::from_value(v).unwrap();
            line.opens()
        };
        let don =
            |mo: Value| json!({ "id": 3, "loai": "don", "don": "900112", "trich": "x", "mo": mo });
        assert_eq!(
            opens(don(json!({ "id_don": 7, "tin": 0 }))),
            Some(Opens::Message("7".into(), Some(0)))
        );
        // The message is gone from the order: the order still opens.
        assert_eq!(
            opens(don(json!({ "id_don": 7 }))),
            Some(Opens::Message("7".into(), None))
        );
        let tep = json!({ "id_don": 7, "phan": "1-Bản vẽ khách", "ten": "ve.pdf", "duong_dan": "C:\\thu\\ve.pdf" });
        assert_eq!(
            opens(don(tep)),
            Some(Opens::File(Some("C:\\thu\\ve.pdf".into())))
        );
        assert_eq!(
            opens(don(
                json!({ "id_don": 7, "ten": "ve.pdf", "duong_dan": null })
            )),
            Some(Opens::File(None))
        );
        // An order that is not in the store yet has nothing to open.
        assert_eq!(
            opens(json!({ "loai": "don", "don": "900999", "tin": "2" })),
            None
        );
        let web = json!({ "loai": "web", "dia_chi": "https://tu-dien.test/bend" });
        assert_eq!(
            opens(web),
            Some(Opens::Web("https://tu-dien.test/bend".into()))
        );
        assert_eq!(opens(json!({ "loai": "tep", "tep": "bang.xlsx" })), None);
    }

    #[test]
    fn a_change_says_who_made_it() {
        let v = signed("du-lieu", json!({ "hanh_dong": "sua" }), "An");
        let want = json!({ "hanh_dong": "sua", "dau_vet": { "ai": "nguoi", "thay_mat": "An" } });
        assert_eq!(v, want);
        // Confirming and choosing are said in a person's name; proposing is not.
        for (what, named) in [("xac-nhan", true), ("chon", true), ("them", false)] {
            let v = signed(PROOF, json!({ "hanh_dong": what }), "An");
            assert_eq!(v["nguoi"] == "An", named, "{what}");
        }
    }
}

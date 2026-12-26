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
/// The one value the row is there for is not known yet.
pub const NO_DATA: &str = "Thiếu dữ liệu";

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

/// Adds the person who makes the change: for the trace in the history, and as the one who confirms
/// or chooses.
pub fn signed(tool: &str, mut args: Value, name: &str) -> Value {
    if tool == PROOF
        && matches!(
            args["hanh_dong"].as_str(),
            Some("xac-nhan" | "chon" | "dien")
        )
    {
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

    #[test]
    fn a_value_is_approved_in_the_name_of_the_person_at_the_screen() {
        let v = signed(PROOF, json!({ "hanh_dong": "dien" }), "An");
        assert_eq!(v["nguoi"], "An");
    }
}

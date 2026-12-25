//! G18j 4.8, 4.11 and article 6: what the store answers to the search across all of it, the quick
//! check of one plate, the question it drafts, and the holes near a bend line.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::plugin_kho::loose;
use crate::plugin_kho_du::{DATA, ORDERS, PAGE, Row, or_empty, query, typed};

pub const CHECK: &str = "kiem-tra";

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct FoundRow {
    #[serde(deserialize_with = "or_empty")]
    pub ma_id: String,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    /// The words that match.
    #[serde(deserialize_with = "or_empty")]
    pub khop: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct FoundTable {
    pub bang: String,
    pub nhan: String,
    /// All the rows that match; `dong` has the best three.
    pub so: u64,
    pub dong: Vec<FoundRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct FoundPart {
    pub nhan: String,
    pub bang: Vec<FoundTable>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Found {
    pub tong: u64,
    pub muc: Vec<FoundPart>,
}

/// The query of the search. One Latin letter is in nearly every row: it asks nothing.
pub fn find_query(words: &str) -> Option<Value> {
    let words = words.trim();
    if words.is_empty() || (words.is_ascii() && words.len() < 2) {
        return None;
    }
    let args = json!({ "hanh_dong": "tim", "tim": words });
    Some(query(&format!("tim:{words}"), DATA, args))
}

/// The words as the store wrote them in `cell`: the lists of the orders and of their messages do not
/// read as loosely as the search, `z 101` would find no order Z-101 there.
pub fn as_written(words: &str, cell: &str) -> String {
    let want = loose(words);
    let at: Vec<usize> = (cell.char_indices().map(|c| c.0))
        .chain([cell.len()])
        .collect();
    let mut parts =
        (at.iter().enumerate()).flat_map(|(i, a)| at[i..].iter().map(|b| &cell[*a..*b]));
    (parts.find(|p| !want.is_empty() && loose(p) == want))
        .unwrap_or(words)
        .trim()
        .to_owned()
}

/// The laws that decide about one row, its own first and then those of the whole store.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Laws {
    pub dong: Vec<Row>,
}

impl Laws {
    /// Those of the row itself, and those about everything.
    pub fn split(self) -> (Vec<Row>, Vec<Row>) {
        (self.dong.into_iter()).partition(|r| r.get("qua").is_none_or(|q| q != "Cả kho"))
    }
}

pub fn laws_query(ma: &str) -> Value {
    let args = json!({ "hanh_dong": "luat-cua", "ma": ma });
    query(&format!("lc:{ma}"), DATA, args)
}

/// What a person typed about one plate, box by box.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plate {
    pub khach: String,
    pub vat_lieu: String,
    pub do_day: String,
    pub khuon: String,
    pub cach: String,
    /// The order being made: it is no reference for itself.
    pub don: String,
}

impl Plate {
    /// The boxes with something in them, or the box whose number cannot be read.
    pub fn args(&self, action: &str) -> Result<Value, &'static str> {
        let mut all = Map::new();
        all.insert("hanh_dong".into(), action.into());
        for (key, kind, s) in [
            ("khach", "chu", &self.khach),
            ("vat_lieu", "chu", &self.vat_lieu),
            ("do_day", "so", &self.do_day),
            ("khuon", "chu", &self.khuon),
            ("cach", "so", &self.cach),
            ("don", "chu", &self.don),
        ] {
            let v = typed(kind, s).ok_or(key)?;
            if !v.is_null() {
                all.insert(key.into(), v);
            }
        }
        Ok(all.into())
    }
}

/// What the store took a box to mean; `hieu` is `None` when it does not know the words.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Meant {
    pub nhap: String,
    pub hieu: Option<String>,
}

/// An old order the question goes by.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Past {
    /// Of the hole, or of the case.
    pub ma_id: String,
    pub don: String,
    /// A case written down for an order the store has no copy of has none.
    pub id_don: Value,
    #[serde(deserialize_with = "or_empty")]
    pub cong_ty: String,
    #[serde(deserialize_with = "or_empty")]
    pub ngay: String,
    pub tam: Option<String>,
    pub cach: Value,
    pub rach_slit: Option<bool>,
    pub cach_lam: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct AnswerOf {
    pub don: String,
    pub ma_id: String,
}

/// Three equal answers of one company: a person may make them its standard (KH-06).
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Proposal {
    pub cong_ty: String,
    pub nhom: String,
    pub noi_dung: String,
    pub cach_lam: String,
    pub don: Vec<AnswerOf>,
    /// The change to send, to which a person adds the evidence.
    pub yeu_cau: Value,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Proposals {
    pub de_nghi: Vec<Proposal>,
}

/// A law the plate runs into.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Broken {
    pub ma: String,
    pub ma_id: String,
    /// `Chặn`, `Hỏi` or `Báo`.
    pub muc: String,
    #[serde(deserialize_with = "or_empty")]
    pub vi: String,
    pub cau_hoi: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Unchecked {
    pub viec: String,
    pub vi: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Elsewhere {
    pub ma: String,
    pub khi: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Checked {
    pub ket_luan: String,
    pub hieu: Vec<Meant>,
    pub vuong: Vec<Broken>,
    pub chua_kiem: Vec<Unchecked>,
    pub khong_kiem_o_day: Vec<Elsewhere>,
}

/// The change that writes down what the person in charge answered.
#[derive(Debug, Clone, PartialEq, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Reply {
    pub hanh_dong: String,
    pub bang: String,
    pub dong: Row,
}

/// A question to copy. The store and this app never send it.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Drafted {
    /// `None`: a law stops the plate, or a standard answers already.
    pub cau_hoi: Option<String>,
    pub tham_khao: Option<Past>,
    /// Orders that did otherwise.
    pub nguoc: Vec<Past>,
    pub luat: Vec<Broken>,
    pub chua_kiem: Vec<Unchecked>,
    pub ghi_tra_loi: Option<Reply>,
    /// For a hole only these two texts count as the same answer.
    pub cach_lam_chon: Vec<String>,
}

/// The change that writes `answer` about `order`.
pub fn reply(draft: &Reply, answer: &str, order: &str) -> Value {
    let mut r = draft.clone();
    r.dong.insert("cach_lam".into(), answer.trim().into());
    r.dong.insert("don".into(), order.trim().into());
    json!(r)
}

/// A hole near a bend line, measured by the store in the drawing of a plate.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Hole {
    pub ma_id: String,
    pub id_don: Value,
    #[serde(deserialize_with = "or_empty")]
    pub don: String,
    #[serde(deserialize_with = "or_empty")]
    pub cong_ty: String,
    #[serde(deserialize_with = "or_empty")]
    pub tam: String,
    #[serde(deserialize_with = "or_empty")]
    pub vat_lieu: String,
    pub do_day: Value,
    #[serde(deserialize_with = "or_empty")]
    pub khuon: String,
    /// `null`: the store could not tell; `ly_do` says why.
    pub cach: Value,
    pub l_min: Value,
    pub rach_slit: Option<bool>,
    #[serde(deserialize_with = "or_empty")]
    pub ngay_xong: String,
    #[serde(deserialize_with = "or_empty")]
    pub ly_do: String,
}

impl Hole {
    /// Never an order to go by.
    pub fn unsure(&self) -> bool {
        self.cach.is_null() || self.l_min.is_null() || self.rach_slit.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Holes {
    pub tong: u64,
    pub lo: Vec<Hole>,
}

/// One page of the holes of this company, material and die, each a part of the name; `unsure`: only
/// those the store could not measure.
pub fn holes_query(of: [&str; 3], unsure: bool, from: u64) -> Value {
    let mut a = json!({ "hanh_dong": "lo-gan-be", "gioi_han": PAGE, "tu": from });
    for (key, s) in ["khach", "vat_lieu", "khuon"].into_iter().zip(of) {
        if !s.trim().is_empty() {
            a[key] = s.trim().into();
        }
    }
    if unsure {
        a["chua_ro"] = true.into();
    }
    query("lo", ORDERS, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_kho::Kho;

    #[test]
    fn one_latin_letter_asks_nothing_and_one_kanji_does() {
        assert_eq!(find_query(" s "), None);
        assert_eq!(find_query(""), None);
        let q = find_query("曲").unwrap();
        assert_eq!(q["args"], json!({ "hanh_dong": "tim", "tim": "曲" }));
        // Each search has a name of its own: its answer is not that of another one.
        assert_ne!(
            find_query("sus").unwrap()["khoa"],
            find_query("sus3").unwrap()["khoa"]
        );
    }

    #[test]
    fn a_table_is_filtered_by_the_words_as_they_stand_in_it() {
        assert_eq!(as_written("be mat", "Bề mặt gương"), "Bề mặt");
        assert_eq!(as_written("ＳＵＳ　304", "Tấm SUS-304 2B"), "SUS-304");
        // Words that stand apart, or nothing to read them from.
        assert_eq!(as_written("gương 2B", "Bề mặt gương"), "gương 2B");
        assert_eq!(as_written("slit", ""), "slit");
        assert_eq!(loose("Đường  bẻ"), "duongbe");
        // Another letter, not another mark.
        assert_ne!(loose("が"), loose("か"));
    }

    #[test]
    fn a_refusal_names_its_boxes_until_the_next_answer() {
        let old: Kho = serde_json::from_value(json!({ "ban": 3 })).unwrap();
        let light = |v: Value| serde_json::from_value::<Kho>(v).unwrap();
        let no = light(json!({ "hoi": {}, "loi": "Thiếu ngày.", "loi_o": ["bang_chung.ngay"] }))
            .over(old);
        assert_eq!(
            (no.ban, no.loi_o.clone()),
            (3, vec!["bang_chung.ngay".to_owned()])
        );
        assert!(light(json!({ "hoi": {} })).over(no).loi_o.is_empty());
    }

    #[test]
    fn only_filled_boxes_are_sent_and_a_bad_number_names_its_box() {
        let mut p = Plate {
            khach: " Khách A ".into(),
            do_day: "1,2".into(),
            ..Plate::default()
        };
        let want = json!({ "hanh_dong": "nhanh", "khach": "Khách A", "do_day": 1.2 });
        assert_eq!(p.args("nhanh"), Ok(want));
        p.cach = "tám".into();
        assert_eq!(p.args("nhanh"), Err("cach"));
    }

    #[test]
    fn a_check_reads_with_nulls_and_with_boxes_of_a_newer_store() {
        let v = json!({ "ket_luan": "Hỏi", "hieu": [{ "o": "khach", "nhap": "X", "hieu": null, "ma_id": null }],
            "vuong": [{ "ma": "GC-06", "ma_id": "L-GC-06", "muc": "Hỏi", "vi": null, "cau_hoi": "Có cần rạch không?", "moi": 1 }],
            "chua_kiem": [{ "viec": "bẻ", "vi": "chưa nhập khuôn" }], "khong_kiem_o_day": [{ "ma": "VL-06", "khi": "Khổ" }] });
        let c: Checked = serde_json::from_value(v).unwrap();
        assert_eq!((c.hieu[0].hieu.clone(), c.vuong[0].vi.as_str()), (None, ""));
        assert_eq!(c.vuong[0].cau_hoi.as_deref(), Some("Có cần rạch không?"));
    }

    #[test]
    fn the_answer_goes_into_the_change_the_store_prepared() {
        let r: Reply = serde_json::from_value(json!({ "hanh_dong": "them", "bang": "truong_hop",
            "dong": { "nhom": "Bẻ", "noi_dung": "Lỗ gần đường bẻ", "cach_lam": "", "don": "" } }))
        .unwrap();
        assert_eq!(
            reply(&r, "Rạch スリット", " 900112 "),
            json!({ "hanh_dong": "them", "bang": "truong_hop",
                "dong": { "nhom": "Bẻ", "noi_dung": "Lỗ gần đường bẻ", "cach_lam": "Rạch スリット", "don": "900112" } })
        );
    }

    #[test]
    fn a_hole_the_store_could_not_measure_is_unsure() {
        let of = |v: Value| serde_json::from_value::<Hole>(v).unwrap();
        assert!(
            of(json!({ "cach": null, "tam": null, "ly_do": "bản vẽ không ghi khuôn (V=...)" }))
                .unsure()
        );
        // Measured, but nobody knows the least L of its die.
        assert!(of(json!({ "cach": 5, "l_min": null, "rach_slit": true })).unsure());
        assert!(!of(json!({ "cach": 5, "l_min": 8.5, "rach_slit": false })).unsure());
    }

    #[test]
    fn the_laws_of_a_row_stand_apart_from_those_of_the_whole_store() {
        let v = json!({ "tong": 2, "dong": [{ "ma": "VL-01", "qua": "SUS304 2B" }, { "ma": "KB-01", "qua": "Cả kho" }] });
        let (own, all) = serde_json::from_value::<Laws>(v).unwrap().split();
        assert_eq!(
            (own[0]["ma"].as_str(), all[0]["ma"].as_str()),
            (Some("VL-01"), Some("KB-01"))
        );
        assert_eq!((own.len(), all.len()), (1, 1));
    }

    #[test]
    fn the_holes_are_asked_a_page_at_a_time() {
        let q = holes_query([" A ", "", " "], true, 50);
        assert_eq!(
            q["args"],
            json!({ "hanh_dong": "lo-gan-be", "gioi_han": 50, "tu": 50, "khach": "A", "chua_ro": true })
        );
        assert_eq!(
            holes_query([""; 3], false, 0)["args"],
            json!({ "hanh_dong": "lo-gan-be", "gioi_han": 50, "tu": 0 })
        );
        assert_eq!(
            holes_query(["", " SUS304 2B", "V12"], false, 0)["args"],
            json!({ "hanh_dong": "lo-gan-be", "gioi_han": 50, "tu": 0, "vat_lieu": "SUS304 2B", "khuon": "V12" })
        );
    }
}

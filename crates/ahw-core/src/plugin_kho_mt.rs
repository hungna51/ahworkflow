//! G18i M3: what the read-only tool `mui-ten` of the knowledge store answers: which entry is joined
//! to which, by what relation, and on what evidence. The store works it out from its tables.

use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

use crate::plugin_kho_du::{or_empty, text};

/// The tool that follows the arrows of the store.
pub const ARROWS: &str = "mui-ten";

/// The other way round of a relation.
const BACK: &str = "ngược";

/// One end of an arrow. Without an ID it is a word the store found no entry for.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct End {
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    /// The word as it is written.
    #[serde(deserialize_with = "or_empty")]
    pub chu: String,
    #[serde(deserialize_with = "or_empty")]
    pub bang: String,
    #[serde(deserialize_with = "or_empty")]
    pub bang_chung: String,
}

impl End {
    pub fn name(&self) -> &str {
        if self.ten.is_empty() {
            &self.chu
        } else {
            &self.ten
        }
    }
}

/// How the store worked out an arrow that nobody wrote.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Because {
    pub kieu: String,
    pub tu_dong: Vec<String>,
}

/// One arrow, seen from the entry that was asked for.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Arrow {
    pub tu: End,
    pub toi: End,
    /// The row it is read from.
    #[serde(deserialize_with = "or_empty")]
    pub dong: String,
    #[serde(deserialize_with = "or_empty")]
    pub bang_chung: String,
    pub property: Map<String, Value>,
    /// The properties this row leaves empty.
    pub chua_co: Vec<String>,
    /// Why it joins nothing.
    pub chua_noi: Option<String>,
    pub suy_ra: Option<Because>,
}

/// The arrows of one relation.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Branch {
    pub quan_he: String,
    /// Empty for a relation that is not in the table of relations.
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    pub chieu: String,
    pub buoc: u32,
    /// The answer may hold fewer.
    pub tong: u64,
    /// The unit of a property.
    pub don_vi: BTreeMap<String, String>,
    pub muc: Vec<Arrow>,
}

impl Branch {
    pub fn is_back(&self) -> bool {
        self.chieu == BACK
    }

    /// What this arrow carries: name and value with its unit.
    pub fn carried(&self, arrow: &Arrow) -> Vec<(String, String)> {
        let with_unit = |(name, v): (&String, &Value)| {
            let unit = self.don_vi.get(name).map(|u| format!(" {u}"));
            let value = Some(text(v)).filter(|s| !s.is_empty())?;
            Some((name.clone(), value + &unit.unwrap_or_default()))
        };
        arrow.property.iter().filter_map(with_unit).collect()
    }
}

/// An entry reached over several relations.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Inferred {
    pub kieu: String,
    pub toi: End,
    pub qua: Vec<String>,
}

/// `di`: the arrows of one entry.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Arrows {
    pub tu: End,
    pub nhanh: Vec<Branch>,
    pub suy_ra: Vec<Inferred>,
    #[serde(deserialize_with = "or_empty")]
    pub nhac: String,
}

/// A property a relation is defined with.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Property {
    pub ten: String,
    #[serde(deserialize_with = "or_empty")]
    pub kieu: String,
    #[serde(deserialize_with = "or_empty")]
    pub don_vi: String,
    #[serde(deserialize_with = "or_empty")]
    pub bat_buoc: String,
    #[serde(deserialize_with = "or_empty")]
    pub tinh_trang: String,
}

/// Rows of a relation that join nothing, for one reason.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Unjoined {
    pub vi: String,
    pub so: u64,
    pub vi_du: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Word {
    pub chu: String,
    pub so_dong: u64,
}

/// One relation of the table of relations, with what it joins now.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Relation {
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    pub ten: String,
    pub tu: String,
    pub quan_he: String,
    pub toi: String,
    #[serde(deserialize_with = "or_empty")]
    pub chieu_nguoc: String,
    #[serde(deserialize_with = "or_empty")]
    pub kieu: String,
    #[serde(deserialize_with = "or_empty")]
    pub lay_tu: String,
    /// Why the store cannot join it yet.
    #[serde(deserialize_with = "or_empty")]
    pub chua_co_nguon: String,
    pub property: Vec<Property>,
    pub noi_duoc: u64,
    pub chua_noi: u64,
    pub vi_sao: Vec<Unjoined>,
}

/// `quan-he`: every relation, and the arrows that belong to none.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Relations {
    pub quan_he: Vec<Relation>,
    pub ngoai_bang: Vec<Relation>,
}

/// Something a type has, and the type it comes from.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Trait {
    /// The value, or the name of a relation.
    #[serde(alias = "ten")]
    pub gia_tri: String,
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    pub tu: String,
    /// Taken from a parent.
    pub suy_ra: bool,
}

/// A rule a type follows.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct TypeRule {
    pub ma: String,
    pub khi: String,
    pub thi: String,
    pub muc: String,
    pub tu: String,
    pub suy_ra: bool,
}

/// `loai`: a type with everything it has from its parents.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Type {
    pub ma: String,
    pub ten: String,
    #[serde(deserialize_with = "or_empty")]
    pub bang_chung: String,
    pub cha: Vec<String>,
    pub phai_co: Vec<Trait>,
    pub co_the_co: Vec<Trait>,
    pub khong_the_la: Vec<Trait>,
    pub quan_he: Vec<Trait>,
    pub luat: Vec<TypeRule>,
}

/// One entry below a name, with its plates.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Below {
    pub ma: String,
    pub ten: String,
    pub so_tam: u64,
}

/// `gom`: what stands below a name.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Group {
    pub ma: String,
    pub ten: String,
    pub loai: String,
    pub so_tam: u64,
    pub gom: Vec<Below>,
    /// Plates whose word joins nothing: they may belong here too.
    pub tam_chua_noi: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_kho_du::answer;
    use serde_json::json;

    fn read<T: serde::de::DeserializeOwned>(v: Value) -> T {
        answer(&Map::from_iter([("a".to_owned(), v)]), "a").expect("reads")
    }

    #[test]
    fn the_arrows_of_an_entry_are_read_with_their_units() {
        let a: Arrows = read(json!({
            "tu": { "ma": "D-KN-0004", "ten": "V9", "bang": "khuon", "bang_chung": null },
            "nhanh": [{
                "quan_he": "có số bẻ", "ma": "Q-QH-0012", "ten": "Số bẻ bẻ bằng Khuôn nhấn", "chieu": "ngược",
                "kieu": "Hai chiều", "buoc": 1, "tong": 30, "don_vi": { "Denta bẻ": "mm", "Góc": "độ" },
                "muc": [{
                    "tu": { "ma": "D-KN-0004", "ten": "V9" }, "toi": { "ma": "D-BE-0009", "ten": "SUS · 1 · V9" },
                    "dong": "D-BE-0009", "bang_chung": "Tệp thử, dòng 9",
                    "property": { "Denta bẻ": 1.5, "Góc": 90, "Chữ gốc": "V9" }, "chua_co": ["Z nhỏ nhất"]
                }]
            }],
            "suy_ra": [{ "kieu": "Bắc cầu", "toi": { "ma": "T-TP-0001", "ten": "Inox" }, "qua": ["Một", "Hai"] }],
            "hoi": []
        }));
        let b = &a.nhanh[0];
        assert!(b.is_back());
        assert_eq!((b.tong, b.muc.len()), (30, 1));
        let own = |n: &str, v: &str| (n.to_owned(), v.to_owned());
        assert_eq!(
            b.carried(&b.muc[0]),
            [
                own("Chữ gốc", "V9"),
                own("Denta bẻ", "1.5 mm"),
                own("Góc", "90 độ"),
            ]
        );
        assert_eq!(b.muc[0].chua_co, ["Z nhỏ nhất"]);
        assert_eq!(a.suy_ra[0].toi.name(), "Inox");
        assert_eq!(a.tu.bang_chung, "");
    }

    #[test]
    fn a_word_without_an_entry_and_an_inferred_arrow_are_told_apart() {
        let a: Arrows = read(json!({
            "tu": { "ma": "D-TAM-7-A1", "ten": "A1" },
            "nhanh": [{ "quan_he": "làm từ", "ma": null, "ten": null, "chieu": "xuôi", "tong": 2, "muc": [
                { "toi": { "ma": null, "chu": "LẠ-1" }, "chua_noi": "Kho không có tên này", "dong": null },
                { "toi": { "ma": "D-LOI-0001", "ten": "Lỗi" }, "suy_ra": { "kieu": "Nội dung lỗi có đúng tên tấm", "tu_dong": ["D-LOI-0001"] } }
            ] }]
        }));
        let [word, guess] = a.nhanh[0].muc.as_slice() else {
            panic!("two arrows");
        };
        assert_eq!(word.toi.name(), "LẠ-1");
        assert!(word.toi.ma.is_empty() && word.chua_noi.is_some());
        assert!(guess.chua_noi.is_none() && guess.suy_ra.is_some());
    }

    #[test]
    fn a_relation_says_what_it_joins_and_why_not() {
        let r: Relations = read(json!({
            "quan_he": [
                { "ma": "Q-QH-0011", "ten": "Tấm làm từ Vật liệu", "tu": "Tấm", "quan_he": "làm từ", "toi": "Vật liệu",
                  "chieu_nguoc": "dùng ở tấm", "kieu": "Bắc cầu", "mang": "GC", "lay_tu": "Bảng Tấm, cột Vật liệu", "chua_co_nguon": "",
                  "property": [{ "ten": "Độ dày", "kieu": "Số", "don_vi": "mm", "bat_buoc": "Có", "tinh_trang": "Có sẵn" },
                               { "ten": "Chữ gốc", "kieu": "Chữ", "don_vi": null, "bat_buoc": "Có", "tinh_trang": "Có sẵn" }],
                  "noi_duoc": 8, "chua_noi": 3, "vi_sao": [{ "vi": "Kho không có tên này", "so": 3, "vi_du": [{ "chu": "LẠ-1", "so_dong": 3 }] }] },
                { "ma": "Q-QH-0020", "ten": "Giá", "chua_co_nguon": "Làm ở phần Giá", "noi_duoc": 0, "chua_noi": 0 }
            ],
            "ngoai_bang": [{ "ma": null, "ten": "Trường hợp gặp ở Đơn", "noi_duoc": 2, "chua_noi": 0 }]
        }));
        assert_eq!(r.quan_he[0].property[1].don_vi, "");
        assert_eq!(r.quan_he[0].vi_sao[0].vi_du[0].chu, "LẠ-1");
        assert_eq!(r.quan_he[1].chua_co_nguon, "Làm ở phần Giá");
        assert_eq!(r.ngoai_bang[0].ma, "");
    }

    #[test]
    fn a_type_and_a_group_are_read() {
        let l: Type = read(json!({
            "ma": "Q-LO-0014", "ten": "Khuôn U", "cha": ["Khuôn nhấn"],
            "phai_co": [{ "gia_tri": "Tên", "tu": "Khuôn nhấn", "suy_ra": true }],
            "khong_the_la": [{ "gia_tri": "Khuôn V", "tu": "Khuôn U", "suy_ra": false }],
            "quan_he": [{ "ma": "Q-QH-0014", "ten": "Khuôn U là một kiểu của Khuôn nhấn", "tu": "Khuôn U", "suy_ra": false }],
            "luat": [{ "ma": "L-GC-01", "khi": "Khi", "thi": "Thì", "muc": "Hỏi", "tu": "Khuôn nhấn", "suy_ra": true }],
            "con": []
        }));
        assert_eq!(l.quan_he[0].gia_tri, "Khuôn U là một kiểu của Khuôn nhấn");
        assert!(l.phai_co[0].suy_ra && !l.khong_the_la[0].suy_ra);
        assert_eq!(l.luat[0].ma, "L-GC-01");
        let g: Group = read(json!({
            "ma": "T-TP-0028", "ten": "Nhôm", "loai": "Nhóm vật liệu", "cung_ten": [], "so_tam": 31, "so_luong": 68,
            "gom": [{ "ma": "T-VL-0002", "ten": "A1", "so_tam": 31, "so_luong": 68, "bang_chung": null }], "tam_chua_noi": 5, "suy_ra": null
        }));
        assert_eq!((g.so_tam, g.gom[0].so_tam, g.tam_chua_noi), (31, 31, 5));
    }
}

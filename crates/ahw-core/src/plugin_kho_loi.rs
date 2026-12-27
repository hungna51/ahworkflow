//! G26: the errors found on orders, their 8D sheets, the checklist and the checked standards, as
//! `du-lieu` answers them, and how the lists on the screen are filtered.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use crate::plugin_kho::loose;
use crate::plugin_kho_dl::ask;
use crate::plugin_kho_du::{DATA, Row, or_empty, text};

/// The tables of the errors. A store that lacks `SHEET_LINES` is from before them.
pub const FAULTS: &str = "loi_don";
pub const FAULT_GROUPS: &str = "nhom_loi";
pub const SHEET_LINES: &str = "phieu_8d";
pub const CHECKLIST: &str = "checklist";
pub const CHECKED_RULES: &str = "quy_chuan_kiem";

/// A possible cause of a group.
const CAUSE: &str = "Ứng viên";
/// A line an AI wrote, and one a person took.
pub const OFFERED: &str = "Đề nghị";
pub const TAKEN: &str = "Đã nhận";
/// Fewer than this say little about a trend.
pub const FEW: u64 = 10;
/// Who can report an error.
pub const REPORTERS: [&str; 3] = ["Khách báo", "OHTA báo", "Nội bộ"];

/// `du-lieu loi`: every error, newest first, and the counts.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Faults {
    pub tong: u64,
    /// Reported by an AI, not counted until a person takes them.
    #[serde(deserialize_with = "or_empty")]
    pub cho_nhan: u64,
    #[serde(deserialize_with = "or_empty")]
    pub bao: BTreeMap<String, u64>,
    /// The day the count of late errors starts.
    #[serde(deserialize_with = "or_empty")]
    pub gan_day_tu: String,
    pub nhom: Vec<FaultGroup>,
    pub loi: Vec<Fault>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct FaultGroup {
    /// `None`: the errors without a group.
    pub ma_id: Option<String>,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    pub so: u64,
    pub khach: u64,
    pub gan_day: u64,
    #[serde(deserialize_with = "or_empty")]
    pub co_phieu: bool,
    #[serde(deserialize_with = "or_empty")]
    pub mo_ta: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Fault {
    pub id: Value,
    #[serde(deserialize_with = "or_empty")]
    pub ma_id: String,
    #[serde(deserialize_with = "or_empty")]
    pub don: String,
    #[serde(deserialize_with = "or_empty")]
    pub ngay: String,
    #[serde(deserialize_with = "or_empty")]
    pub bao: String,
    pub nhom: Option<String>,
    #[serde(deserialize_with = "or_empty")]
    pub loai: String,
    #[serde(deserialize_with = "or_empty")]
    pub noi_dung: String,
    pub tam: Value,
    #[serde(deserialize_with = "or_empty")]
    pub cho_nhan: bool,
    /// Lines of its sheet that wait for a person.
    #[serde(deserialize_with = "or_empty")]
    pub de_nghi: u64,
    /// `null`: its order is not in the store.
    pub id_don: Value,
    /// The code of that order when it is another one.
    #[serde(deserialize_with = "or_empty")]
    pub don_kho: String,
    #[serde(deserialize_with = "or_empty")]
    pub buoc: Vec<u8>,
    #[serde(deserialize_with = "or_empty")]
    pub ro_ban_sua: bool,
    #[serde(deserialize_with = "or_empty")]
    pub nguon: String,
}

/// How much of a step is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filled {
    Blank,
    Part,
    Whole,
}

impl Filled {
    pub fn words(self) -> &'static str {
        match self {
            Filled::Blank => "Còn trống",
            Filled::Part => "Có một phần",
            Filled::Whole => "Đã ghi",
        }
    }

    /// As `phieu-loi` writes it; what is not known counts as nothing written.
    pub fn of(words: &str) -> Filled {
        [Filled::Whole, Filled::Part]
            .into_iter()
            .find(|f| f.words() == words)
            .unwrap_or(Filled::Blank)
    }
}

/// What an error still lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lack {
    #[default]
    Nothing,
    /// D4 is empty.
    Cause,
    /// Nobody knows which files are the corrected ones.
    Fix,
    /// Something an AI wrote waits for a person.
    Offer,
}

impl Fault {
    /// Always eight, D1 to D8.
    pub fn steps(&self) -> [Filled; 8] {
        std::array::from_fn(|i| match self.buoc.get(i) {
            Some(2) => Filled::Whole,
            Some(1) => Filled::Part,
            _ => Filled::Blank,
        })
    }

    /// Its ID, or only the number of it: links name a row both ways.
    pub fn is_called(&self, id: &str) -> bool {
        is_called(&self.ma_id, id) || text(&self.id) == id
    }
}

/// Whether `id` is this ID or the number it ends with (`1` for `D-LOI-0001`).
pub fn is_called(ma_id: &str, id: &str) -> bool {
    let number = |s: &str| s.rsplit('-').next().and_then(|n| n.parse::<u64>().ok());
    ma_id == id || (!id.contains('-') && number(ma_id).is_some() && number(ma_id) == number(id))
}

/// What the list of the errors is narrowed to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sieve {
    /// Part of an order code or any words.
    pub find: String,
    /// A group by its name; empty for the errors without one.
    pub group: Option<String>,
    /// Empty: whoever reported it.
    pub from: String,
    pub lack: Lack,
}

impl Sieve {
    pub fn takes(&self, f: &Fault) -> bool {
        let find = loose(&self.find);
        let of_group = |g: &String| f.nhom.as_deref().unwrap_or_default() == g;
        let tam = text(&f.tam);
        let words = [&f.don, &f.don_kho, &f.noi_dung, &f.loai, &tam];
        self.group.as_ref().is_none_or(of_group)
            && (self.from.is_empty() || self.from == f.bao)
            && match self.lack {
                Lack::Nothing => true,
                Lack::Cause => f.steps()[3] == Filled::Blank,
                Lack::Fix => !f.ro_ban_sua,
                Lack::Offer => f.cho_nhan || f.de_nghi > 0,
            }
            && (find.is_empty()
                || words.into_iter().any(|w| loose(w).contains(&find))
                // Every ID holds «loi»: only its beginning counts.
                || loose(&f.ma_id).starts_with(&find)
                || (f.nhom.iter()).any(|g| loose(g).contains(&find)))
    }
}

/// Earlier errors to look at before a new one is written: those of the same order, then those of the
/// same group, newest first.
pub fn alike<'a>(all: &'a [Fault], group: &str, order: &str) -> Vec<&'a Fault> {
    let same_order = |f: &&Fault| !order.trim().is_empty() && f.don == order.trim();
    let mut found: Vec<&Fault> = all.iter().filter(same_order).collect();
    found.extend(
        (all.iter())
            .filter(|f| !group.is_empty() && f.nhom.as_deref() == Some(group))
            .filter(|f| !same_order(f)),
    );
    found
}

/// One written line of a step.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct SheetLine {
    pub id: Value,
    #[serde(deserialize_with = "or_empty")]
    pub ma_id: String,
    /// `1` for a possible cause, `1.2` for a link of its chain.
    #[serde(deserialize_with = "or_empty")]
    pub vi_tri: String,
    #[serde(deserialize_with = "or_empty")]
    pub loai: String,
    #[serde(deserialize_with = "or_empty")]
    pub noi_dung: String,
    /// What speaks for it, and what against.
    #[serde(deserialize_with = "or_empty")]
    pub thuan: String,
    #[serde(deserialize_with = "or_empty")]
    pub chong: String,
    #[serde(deserialize_with = "or_empty")]
    pub nguon: String,
    #[serde(deserialize_with = "or_empty")]
    pub tinh_trang: String,
    #[serde(deserialize_with = "or_empty")]
    pub nguoi: String,
    #[serde(deserialize_with = "or_empty")]
    pub ngay: String,
}

impl SheetLine {
    /// Waits for a person to take it.
    pub fn is_offered(&self) -> bool {
        self.tinh_trang == OFFERED
    }
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct SheetStep {
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    #[serde(deserialize_with = "or_empty")]
    pub tinh_trang: String,
    /// Only a person writes here.
    #[serde(deserialize_with = "or_empty")]
    pub chi_nguoi: bool,
    /// What is missing, in words.
    #[serde(deserialize_with = "or_empty")]
    pub goi: String,
    #[serde(deserialize_with = "or_empty")]
    pub dong: Vec<SheetLine>,
    /// Lines of the group, not of this error.
    #[serde(deserialize_with = "or_empty")]
    pub goi_y: Vec<SheetLine>,
}

impl SheetStep {
    /// What is missing, said only while nothing is written. The store words it for an error; the
    /// sheet of a group is about the group.
    pub fn reminder(&self, of_group: bool) -> Option<String> {
        let empty = self.dong.is_empty() && Filled::of(&self.tinh_trang) != Filled::Whole;
        let words = Some(self.goi.as_str()).filter(|s| empty && !s.is_empty())?;
        Some(if of_group {
            words.replace("lỗi này", "nhóm này")
        } else {
            words.to_owned()
        })
    }

    /// What the sheet of an error shows of its group: of the causes only what they are, for their
    /// links have no sense away from their chain.
    pub fn hints(&self) -> Vec<&SheetLine> {
        let short = self.ma == "D4" && self.goi_y.iter().any(|l| l.loai == CAUSE);
        (self.goi_y.iter())
            .filter(|l| !short || l.loai == CAUSE)
            .collect()
    }

    /// The lines that wait for a person.
    pub fn offers(&self) -> Vec<SheetLine> {
        (self.dong.iter().filter(|l| l.is_offered()).cloned()).collect()
    }
}

/// One line of the checklist.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct CheckLine {
    #[serde(deserialize_with = "or_empty")]
    pub ma_id: String,
    /// When it is done: reading, drawing, before sending.
    #[serde(deserialize_with = "or_empty")]
    pub luc: String,
    #[serde(deserialize_with = "or_empty")]
    pub noi_dung: String,
    /// The groups it stops, `; ` between them.
    #[serde(deserialize_with = "or_empty")]
    pub nhom: String,
    #[serde(deserialize_with = "or_empty")]
    pub cach: String,
    #[serde(deserialize_with = "or_empty")]
    pub may: String,
    #[serde(deserialize_with = "or_empty")]
    pub ai: String,
    #[serde(deserialize_with = "or_empty")]
    pub script: String,
    /// What the script still lacks.
    #[serde(deserialize_with = "or_empty")]
    pub can_viet: String,
}

/// One checked standard.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct CheckedRule {
    /// How it is checked, as for a line of the checklist.
    #[serde(flatten)]
    pub kiem: CheckLine,
    #[serde(deserialize_with = "or_empty")]
    pub ma_goc: String,
    #[serde(deserialize_with = "or_empty")]
    pub nguon: String,
    #[serde(deserialize_with = "or_empty")]
    pub loai: String,
    #[serde(deserialize_with = "or_empty")]
    pub muc_luc: String,
    /// The company it is for; empty for all.
    #[serde(deserialize_with = "or_empty")]
    pub rieng_cho: String,
    /// The numbers nobody gave yet.
    #[serde(deserialize_with = "or_empty")]
    pub con_thieu: String,
    /// How far the machine's part is.
    #[serde(deserialize_with = "or_empty")]
    pub phan_may: String,
}

/// The rows of a table as `T`, and how many have another shape.
pub fn read_rows<T: DeserializeOwned>(rows: &[Row]) -> (Vec<T>, usize) {
    let all: Vec<T> = (rows.iter())
        .filter_map(|r| serde_json::from_value(Value::Object(r.clone())).ok())
        .collect();
    let bad = rows.len() - all.len();
    (all, bad)
}

/// The answer to `question`: `None` while there is none, `Err` when it has another shape.
pub fn reply<T: DeserializeOwned>(
    data: &Map<String, Value>,
    question: &Value,
) -> Option<Result<T, String>> {
    let v = data.get(question["khoa"].as_str()?)?;
    Some(serde_json::from_value(v.clone()).map_err(|e| e.to_string()))
}

/// What the checked standards are narrowed to; empty for all.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RuleSieve {
    pub find: String,
    pub kind: String,
    pub firm: String,
    pub how: String,
    pub machine: String,
}

impl RuleSieve {
    pub fn takes(&self, r: &CheckedRule) -> bool {
        let find = loose(&self.find);
        let is = |want: &String, has: &String| want.is_empty() || want == has;
        let words = [
            &r.kiem.noi_dung,
            &r.ma_goc,
            &r.muc_luc,
            &r.rieng_cho,
            &r.nguon,
            &r.kiem.may,
            &r.kiem.ai,
            &r.kiem.script,
        ];
        is(&self.kind, &r.loai)
            && is(&self.firm, &r.rieng_cho)
            && is(&self.how, &r.kiem.cach)
            && is(&self.machine, &r.phan_may)
            && (find.is_empty() || words.into_iter().any(|w| loose(w).contains(&find)))
    }
}

/// `phieu-loi`: the sheet of one error, or of a group.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct FaultSheet {
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    pub loi: Option<Fault>,
    pub nhom: Option<FaultGroup>,
    pub buoc: Vec<SheetStep>,
    #[serde(deserialize_with = "or_empty")]
    pub checklist: Vec<CheckLine>,
    #[serde(deserialize_with = "or_empty")]
    pub giong: Vec<Fault>,
}

/// The names of the steps, for a store that leaves one out.
pub const STEPS: [&str; 8] = [
    "Người phụ trách",
    "Mô tả lỗi",
    "Chặn tạm và sửa ngay",
    "Nguyên nhân",
    "Biện pháp",
    "Áp dụng và kiểm hiệu quả",
    "Chặn lặp lại",
    "Đóng phiếu",
];

impl FaultSheet {
    /// D1 to D8, each of them whatever was sent.
    pub fn steps(&self) -> Vec<SheetStep> {
        (STEPS.iter().enumerate())
            .map(|(i, ten)| {
                let ma = format!("D{}", i + 1);
                let mut step = (self.buoc.iter().find(|b| b.ma == ma))
                    .cloned()
                    .unwrap_or_default();
                step.ma = ma;
                if step.ten.is_empty() {
                    step.ten = (*ten).into();
                }
                step
            })
            .collect()
    }
}

/// What a person can write in a step, the sheet of one error or of a group.
pub fn kinds(step: &str, of_group: bool) -> &'static [&'static str] {
    match (step, of_group) {
        ("D1", _) => &["Người chịu trách nhiệm", "Người triển khai", "Người check"],
        ("D2", false) => &["Khách yêu cầu", "Thực tế làm", "Số tấm"],
        ("D2", true) => &["Mô tả"],
        ("D3", _) => &["Bản sửa", "Chặn tạm", "Tấm đang ở", "Chưa rõ"],
        ("D4", false) => &["Vì sao làm sai", "Vì sao check không bắt"],
        ("D4", true) => &[
            "Ứng viên",
            "Mắt xích",
            "Đúng khi",
            "Sai khi",
            "Phép thử rẻ nhất",
        ],
        ("D5", _) => &["Biện pháp", "Cải tiến"],
        ("D6", _) => &["Ngày áp dụng", "Người làm", "Kết quả sau 30 ngày"],
        ("D8", _) => &["Người duyệt", "Ngày đóng"],
        _ => &["Thay đổi cách làm"],
    }
}

/// A possible cause with its links, and when it is right or wrong.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Chain<'a> {
    pub cause: Option<&'a SheetLine>,
    pub links: Vec<&'a SheetLine>,
    pub tests: Vec<&'a SheetLine>,
}

/// The causes of a group taken apart, in the order of their numbers, and the lines of no chain.
pub fn chains(lines: &[SheetLine]) -> (Vec<Chain<'_>>, Vec<&SheetLine>) {
    let number = |s: &str| s.trim().parse::<u32>().unwrap_or(u32::MAX);
    let mut all: BTreeMap<u32, Chain> = BTreeMap::new();
    let mut rest = vec![];
    for l in lines {
        let (head, link) = l.vi_tri.split_once('.').unwrap_or((&l.vi_tri, ""));
        let chain = || number(head);
        match l.loai.as_str() {
            _ if chain() == u32::MAX => rest.push(l),
            CAUSE => all.entry(chain()).or_default().cause = Some(l),
            "Mắt xích" if !link.is_empty() => all.entry(chain()).or_default().links.push(l),
            "Đúng khi" | "Sai khi" => all.entry(chain()).or_default().tests.push(l),
            _ => rest.push(l),
        }
    }
    for c in all.values_mut() {
        c.links
            .sort_by_key(|l| number(l.vi_tri.split_once('.').map_or("", |p| p.1)));
    }
    (all.into_values().collect(), rest)
}

pub fn faults_query() -> Value {
    ask(DATA, json!({ "hanh_dong": "loi" }))
}

pub fn sheet_query(ma: &str) -> Value {
    ask(DATA, json!({ "hanh_dong": "phieu-loi", "ma": ma }))
}

/// What a person typed to report an error.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    pub don: String,
    pub tam: String,
    pub ngay: String,
    pub nhom: String,
    pub bao: String,
    pub noi_dung: String,
    pub nguon: String,
    /// What the customer asked for, what was made, how many plates, where they are, why.
    pub y: [String; 5],
}

/// The step and the kind of each of the five.
const PARTS: [(&str, &str); 5] = [
    ("D2", "Khách yêu cầu"),
    ("D2", "Thực tế làm"),
    ("D2", "Số tấm"),
    ("D3", "Tấm đang ở"),
    ("D4", "Vì sao làm sai"),
];

impl Report {
    /// The first box that must not be empty and is.
    pub fn missing(&self) -> Option<&'static str> {
        [
            ("don", &self.don),
            ("ngay", &self.ngay),
            ("bao", &self.bao),
            ("nhom", &self.nhom),
            ("noi_dung", &self.noi_dung),
        ]
        .into_iter()
        .find(|(_, s)| s.trim().is_empty())
        .map(|(k, _)| k)
    }

    /// The change that adds the error.
    pub fn add(&self) -> Value {
        let mut row = json!({
            "don": self.don.trim(), "ngay": self.ngay.trim(), "nhom": self.nhom, "bao": self.bao,
            // The kind is a word of the old list; a new error has only its group.
            "loai": self.nhom, "noi_dung": self.noi_dung.trim(), "nguon": self.source(),
        });
        if !self.tam.trim().is_empty() {
            row["tam"] = self.tam.trim().into();
        }
        json!({ "hanh_dong": "them", "bang": FAULTS, "dong": row })
    }

    fn source(&self) -> &str {
        Some(self.nguon.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or("Báo trên AHW")
    }

    /// The changes that write what else is known on its sheet.
    pub fn lines(&self, ma: &str) -> Vec<Value> {
        (PARTS.iter().zip(&self.y))
            .filter(|(_, s)| !s.trim().is_empty())
            .map(|((step, kind), s)| {
                let line = SheetLine {
                    loai: (*kind).into(),
                    noi_dung: s.trim().into(),
                    nguon: self.source().into(),
                    ..SheetLine::default()
                };
                add_line(ma, step, &line)
            })
            .collect()
    }
}

fn cells(l: &SheetLine) -> Row {
    let or_null = |s: &str| match s.trim() {
        "" => Value::Null,
        s => s.into(),
    };
    [
        ("vi_tri", &l.vi_tri),
        ("loai", &l.loai),
        ("noi_dung", &l.noi_dung),
        ("thuan", &l.thuan),
        ("chong", &l.chong),
        ("nguon", &l.nguon),
        ("nguoi", &l.nguoi),
        ("ngay", &l.ngay),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), or_null(v)))
    .collect()
}

/// Adds a line a person wrote, so nobody has to take it.
pub fn add_line(ma: &str, step: &str, l: &SheetLine) -> Value {
    let mut row = cells(l);
    row.retain(|_, v| !v.is_null());
    row.insert("cua".into(), ma.into());
    row.insert("buoc".into(), step.into());
    row.insert("tinh_trang".into(), TAKEN.into());
    json!({ "hanh_dong": "them", "bang": SHEET_LINES, "dong": row })
}

/// Only the cells that changed; `None` when nothing did.
pub fn change_line(old: &SheetLine, new: &SheetLine) -> Option<Value> {
    let before = cells(old);
    let mut row = cells(new);
    row.retain(|k, v| before.get(k) != Some(v));
    (!row.is_empty())
        .then(|| json!({ "hanh_dong": "sua", "bang": SHEET_LINES, "id": old.id, "dong": row }))
}

pub fn take_line(id: &Value) -> Value {
    json!({ "hanh_dong": "sua", "bang": SHEET_LINES, "id": id, "dong": { "tinh_trang": TAKEN } })
}

pub fn drop_line(id: &Value) -> Value {
    json!({ "hanh_dong": "bo", "bang": SHEET_LINES, "id": id })
}

pub fn move_fault(id: &Value, group: &str) -> Value {
    json!({ "hanh_dong": "sua", "bang": FAULTS, "id": id, "dong": { "nhom": group } })
}

pub fn take_fault(id: &Value) -> Value {
    json!({ "hanh_dong": "xac-nhan", "bang": FAULTS, "id": id })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invented errors.
    fn faults() -> Faults {
        serde_json::from_value(json!({
            "tong": 3, "cho_nhan": 1, "bao": { "Khách báo": 2, "Nội bộ": 1 }, "gan_day_tu": "2026-07-01",
            "nhom": [{ "ma_id": "T-NL-0001", "ten": "Lỗ thử", "so": 2, "khach": 2, "gan_day": 1, "co_phieu": true },
                { "ma_id": null, "ten": "Chưa xếp nhóm", "so": 1, "khach": 0, "gan_day": 0 }],
            "loi": [
                { "id": 4, "ma_id": "D-LOI-0004", "don": "900004", "ngay": "2026-12-02", "bao": "Nội bộ", "nhom": null, "loai": null, "noi_dung": "Thừa tấm", "tam": 3, "cho_nhan": true, "id_don": null, "buoc": null },
                { "id": 3, "ma_id": "D-LOI-0003", "don": "900001", "ngay": "2026-12-01", "bao": "Khách báo", "nhom": "Lỗ thử", "loai": "Sai lỗ", "noi_dung": "Đường kính sai", "tam": null, "id_don": 7, "don_kho": "900001-A", "buoc": [0, 2, 2, 1, 0, 0, 1, 0], "ro_ban_sua": true },
                { "id": 1, "ma_id": "D-LOI-0001", "de_nghi": 2, "don": "900002", "ngay": "2026-01-05", "bao": "Khách báo", "nhom": "Lỗ thử", "noi_dung": "Thiếu lỗ", "buoc": [0, 1] }]
        }))
        .unwrap()
    }

    fn left(s: &Sieve) -> Vec<String> {
        (faults().loi.iter())
            .filter(|f| s.takes(f))
            .map(|f| f.ma_id.clone())
            .collect()
    }

    #[test]
    fn every_error_has_eight_steps_whatever_the_store_sent() {
        let all = faults().loi;
        assert_eq!(all[0].steps(), [Filled::Blank; 8]);
        let (blank, part, whole) = (Filled::Blank, Filled::Part, Filled::Whole);
        assert_eq!(
            all[1].steps(),
            [blank, whole, whole, part, blank, blank, part, blank]
        );
        assert_eq!(all[2].steps()[1], part);
        assert_eq!(Filled::of("Đã ghi"), whole);
        assert_eq!(Filled::of("chữ lạ"), blank);
    }

    #[test]
    fn the_list_is_narrowed_by_words_group_reporter_and_what_is_missing() {
        let with = |f: fn(&mut Sieve)| {
            let mut s = Sieve::default();
            f(&mut s);
            left(&s)
        };
        assert_eq!(with(|_| {}).len(), 3);
        // The code of the order in the store finds it too, and marks do not matter.
        assert_eq!(with(|s| s.find = "900001-a".into()), ["D-LOI-0003"]);
        assert_eq!(with(|s| s.find = "duong kinh".into()), ["D-LOI-0003"]);
        // «lỗ» is a word of errors, not of the IDs they all have.
        assert_eq!(with(|s| s.find = "lỗ".into()), ["D-LOI-0003", "D-LOI-0001"]);
        assert_eq!(with(|s| s.find = "d-loi-0004".into()), ["D-LOI-0004"]);
        assert_eq!(
            with(|s| s.group = Some("Lỗ thử".into())),
            ["D-LOI-0003", "D-LOI-0001"]
        );
        assert_eq!(with(|s| s.group = Some(String::new())), ["D-LOI-0004"]);
        assert_eq!(with(|s| s.from = "Nội bộ".into()), ["D-LOI-0004"]);
        assert_eq!(with(|s| s.lack = Lack::Cause), ["D-LOI-0004", "D-LOI-0001"]);
        assert_eq!(with(|s| s.lack = Lack::Fix), ["D-LOI-0004", "D-LOI-0001"]);
        assert_eq!(with(|s| s.lack = Lack::Offer), ["D-LOI-0004", "D-LOI-0001"]);
    }

    #[test]
    fn a_sheet_shows_all_eight_steps_even_when_the_store_sends_two() {
        let sheet: FaultSheet = serde_json::from_value(json!({ "ma": "D-LOI-0001", "kieu": "loi",
            "buoc": [{ "ma": "D4", "ten": "Vì sao", "tinh_trang": "Có một phần", "dong": null },
                { "ma": "D1", "tinh_trang": "Còn trống", "chi_nguoi": true }] }))
        .unwrap();
        let all = sheet.steps();
        assert_eq!(all.len(), 8);
        assert_eq!((all[3].ten.as_str(), all[0].chi_nguoi), ("Vì sao", true));
        assert_eq!(
            (all[7].ma.as_str(), all[7].ten.as_str()),
            ("D8", "Đóng phiếu")
        );
        assert!(all.iter().all(|s| !kinds(&s.ma, true).is_empty()));
    }

    #[test]
    fn a_step_says_what_is_missing_only_while_nothing_is_written() {
        let step = |state: &str, dong: Value| -> SheetStep {
            serde_json::from_value(json!({ "ma": "D4", "tinh_trang": state, "dong": dong, "goi": "Chưa ai ghi nguyên nhân của lỗi này." }))
                .unwrap()
        };
        let line = |state: &str| json!({ "noi_dung": "x", "tinh_trang": state });
        let blank = step("Còn trống", json!([]));
        assert_eq!(
            blank.reminder(false).unwrap(),
            "Chưa ai ghi nguyên nhân của lỗi này."
        );
        assert_eq!(
            blank.reminder(true).unwrap(),
            "Chưa ai ghi nguyên nhân của nhóm này."
        );
        let some = step(
            "Có một phần",
            json!([line(OFFERED), line(TAKEN), line(OFFERED)]),
        );
        assert_eq!((some.reminder(true), some.offers().len()), (None, 2));
        assert_eq!(step("Đã ghi", json!([])).reminder(false), None);
    }

    #[test]
    fn what_cannot_be_read_is_told_from_what_is_not_there() {
        let row = |v: Value| v.as_object().unwrap().clone();
        let rows = [
            row(json!({ "noi_dung": "đọc được" })),
            row(json!({ "noi_dung": 5 })),
        ];
        let (all, bad) = read_rows::<CheckLine>(&rows);
        assert_eq!((all.len(), bad), (1, 1));
        let ask = faults_query();
        let mut data = Map::new();
        assert!(reply::<Faults>(&data, &ask).is_none());
        data.insert(text(&ask["khoa"]), json!({ "tong": "nhiều" }));
        assert!(reply::<Faults>(&data, &ask).unwrap().is_err());
        data.insert(text(&ask["khoa"]), json!({ "tong": 3 }));
        assert_eq!(reply::<Faults>(&data, &ask).unwrap().unwrap().tong, 3);
    }

    #[test]
    fn the_hint_about_causes_leaves_out_their_links() {
        let step = |ma: &str| -> SheetStep {
            serde_json::from_value(json!({ "ma": ma, "goi_y": [
                { "loai": "Ứng viên", "noi_dung": "A" }, { "loai": "Mắt xích", "noi_dung": "B" }] }))
            .unwrap()
        };
        assert_eq!(step("D4").hints().len(), 1);
        assert_eq!(step("D5").hints().len(), 2);
    }

    #[test]
    fn a_row_is_named_by_its_id_or_the_number_of_it() {
        let f = &faults().loi[1];
        assert!(f.is_called("D-LOI-0003") && f.is_called("3"));
        assert!(!f.is_called("D-LOI-0001") && !f.is_called("30") && !f.is_called(""));
        assert!(is_called("T-NL-0012", "12") && !is_called("", "12"));
    }

    #[test]
    fn earlier_errors_of_the_same_order_come_first() {
        let all = faults().loi;
        let ids = |l: Vec<&Fault>| l.iter().map(|f| f.ma_id.clone()).collect::<Vec<_>>();
        assert_eq!(
            ids(alike(&all, "Lỗ thử", "900002")),
            ["D-LOI-0001", "D-LOI-0003"]
        );
        assert!(alike(&all, "", "").is_empty());
    }

    #[test]
    fn the_causes_stand_in_chains_and_no_line_is_lost() {
        let line = |loai: &str, at: &str, words: &str| SheetLine {
            loai: loai.into(),
            vi_tri: at.into(),
            noi_dung: words.into(),
            ..SheetLine::default()
        };
        let all = [
            line("Mắt xích", "1.10", "mười"),
            line("Mắt xích", "1.2", "hai"),
            line("Ứng viên", "2", "B"),
            line("Ứng viên", "1", "A"),
            line("Sai khi", "1", "không phải"),
            line("Phép thử rẻ nhất", "", "đo lại"),
            line("Mắt xích", "", "lạc"),
        ];
        let (found, rest) = chains(&all);
        let [a, b] = found.as_slice() else {
            panic!("{found:?}")
        };
        assert_eq!(a.cause.unwrap().noi_dung, "A");
        let links: Vec<_> = a.links.iter().map(|l| l.noi_dung.as_str()).collect();
        assert_eq!(links, ["hai", "mười"]);
        assert_eq!(
            (a.tests.len(), b.cause.unwrap().noi_dung.as_str()),
            (1, "B")
        );
        assert_eq!(rest.len(), 2);
    }

    #[test]
    fn a_report_is_one_error_and_only_the_lines_that_were_typed() {
        let r = Report {
            don: " 900001 ".into(),
            ngay: "2026-12-28".into(),
            nhom: "Lỗ thử".into(),
            bao: "Nội bộ".into(),
            noi_dung: "Đường kính sai".into(),
            y: [
                "Ø10, trang 1".into(),
                String::new(),
                " ".into(),
                "Đã cắt chưa giao".into(),
                String::new(),
            ],
            ..Report::default()
        };
        assert_eq!(Report::default().missing(), Some("don"));
        assert_eq!(r.missing(), None);
        let add = r.add();
        assert_eq!(add["bang"], "loi_don");
        assert_eq!(
            (&add["dong"]["don"], &add["dong"]["nguon"]),
            (&json!("900001"), &json!("Báo trên AHW"))
        );
        assert!(add["dong"].get("tam").is_none() && add.get("bang_chung").is_none());
        let lines = r.lines("D-LOI-0003");
        let got: Vec<_> = lines
            .iter()
            .map(|l| (text(&l["dong"]["buoc"]), text(&l["dong"]["loai"])))
            .collect();
        let want = [("D2", "Khách yêu cầu"), ("D3", "Tấm đang ở")];
        assert_eq!(got, want.map(|(a, b)| (a.to_owned(), b.to_owned())));
        assert_eq!(lines[0]["dong"]["cua"], "D-LOI-0003");
        assert_eq!(lines[0]["dong"]["tinh_trang"], TAKEN);
    }

    #[test]
    fn a_changed_line_sends_only_what_changed() {
        let old = SheetLine {
            id: 9.into(),
            noi_dung: "cũ".into(),
            nguon: "chat".into(),
            ..SheetLine::default()
        };
        assert_eq!(change_line(&old, &old.clone()), None);
        let new = SheetLine {
            noi_dung: "mới".into(),
            nguon: String::new(),
            ..old.clone()
        };
        assert_eq!(
            change_line(&old, &new).unwrap()["dong"],
            json!({ "noi_dung": "mới", "nguon": null })
        );
    }

    #[test]
    fn the_standards_are_narrowed_by_source_company_way_and_machine() {
        let rows: Vec<Row> = [
            json!({ "ma_goc": "A-1", "loai": "Quy chuẩn chung", "noi_dung": "Khổ bàn", "cach": "Máy kiểm", "phan_may": "Kiểm được ngay" }),
            json!({ "ma_goc": "B-1", "loai": "Riêng công ty", "rieng_cho": "Khách A", "noi_dung": "Không ghi giá", "cach": "Máy + AI", "phan_may": "Thiếu số liệu" }),
        ]
        .into_iter()
        .map(|v| v.as_object().unwrap().clone())
        .collect();
        let (all, bad) = read_rows::<CheckedRule>(&rows);
        assert_eq!((all.len(), bad), (2, 0));
        let count = |s: RuleSieve| all.iter().filter(|r| s.takes(r)).count();
        assert_eq!(count(RuleSieve::default()), 2);
        let one = |f: fn(&mut RuleSieve)| {
            let mut s = RuleSieve::default();
            f(&mut s);
            count(s)
        };
        assert_eq!(one(|s| s.firm = "Khách A".into()), 1);
        assert_eq!(one(|s| s.how = "Máy kiểm".into()), 1);
        assert_eq!(one(|s| s.machine = "Phải viết thêm".into()), 0);
        assert_eq!(one(|s| s.kind = "Riêng công ty".into()), 1);
        assert_eq!(one(|s| s.find = "kho ban".into()), 1);
    }
}

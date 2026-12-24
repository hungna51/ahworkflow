//! G18h: what the data tools of the knowledge store (`du-lieu`, `kho-don`) answer, and what the
//! screens ask them. A screen sends the queries it needs; the answer holds them by name.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value, json};

/// Rows on one page of a table or of the order list.
pub const PAGE: u64 = 50;

/// `du-lieu` edits the tables, `kho-don` reads the finished orders.
pub const DATA: &str = "du-lieu";
pub const ORDERS: &str = "kho-don";

/// The store writes `null` where it has no value.
pub(crate) fn or_empty<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    d: D,
) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// One answer of the last queries, read as `T`.
pub fn answer<T: DeserializeOwned>(data: &Map<String, Value>, name: &str) -> Option<T> {
    serde_json::from_value(data.get(name)?.clone()).ok()
}

/// A value as text; nothing for `null`.
pub fn text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(true) => "Có".into(),
        Value::Bool(false) => "Không".into(),
        Value::Array(all) => (all.iter().map(text).filter(|s| !s.is_empty()))
            .collect::<Vec<_>>()
            .join(", "),
        other => other.to_string(),
    }
}

/// An entry whose shape the contract leaves open, on one line: every value it holds, ids left out.
pub fn summary(v: &Value) -> String {
    match v {
        Value::Object(o) => (o.iter())
            .filter(|(k, _)| *k != "id" && !k.starts_with("id_"))
            .map(|(_, v)| summary(v))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        other => text(other),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Column {
    pub ten: String,
    pub nhan: String,
    /// `chu`, `so` or `co`.
    pub kieu: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Table {
    pub ten: String,
    pub nhan: String,
    #[serde(deserialize_with = "or_empty")]
    pub muc: String,
    #[serde(deserialize_with = "or_empty")]
    pub ghi_chu: String,
    pub so_dong: u64,
    pub so_can_xac_nhan: u64,
    pub cot: Vec<Column>,
}

impl Table {
    /// A price or a bend number is written only after its old and new value were seen.
    pub fn asks_first(&self) -> bool {
        // `be_mat` is the list of surfaces, not a bend table: its `muc` is `vat_lieu`.
        self.muc == "gia" || (self.muc == "gia_cong" && self.ten.starts_with("be_"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Tables {
    pub bang: Vec<Table>,
}

pub type Row = Map<String, Value>;

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Rows {
    pub bang: String,
    pub tong: u64,
    pub dong: Vec<Row>,
}

/// The evidence of one entry.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Proof {
    pub co: bool,
    /// The source the store itself wrote down.
    pub tu_dong: Option<String>,
    pub bang_chung: Vec<ProofLine>,
    pub khac_nhau: Vec<Clash>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct ProofLine {
    pub loai: String,
    pub loai_chu: Option<String>,
    pub goi: Option<String>,
    /// `du`: in use.
    pub trang_thai: String,
    /// The file or message is no longer what it was.
    pub doi_nguon: bool,
    /// Its order is not in the store yet, so nobody could look.
    pub chua_doi_chieu: bool,
    pub mo: Option<Source>,
    /// What was typed for it, box by box.
    #[serde(flatten)]
    pub o: Row,
}

/// What to open to see a piece of evidence: a message or a file of an order.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Source {
    pub id_don: Value,
    /// Its place in the chat, from 0.
    pub tin: Option<i64>,
    pub ten: Option<String>,
    pub duong_dan: Option<String>,
}

/// What pressing a piece of evidence opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opens {
    /// An order and the place of the message in its chat; without one the message is gone.
    Message(String, Option<i64>),
    /// Where the file of an order is; `None`: it is gone.
    File(Option<String>),
    Web(String),
}

impl ProofLine {
    /// `None`: a name, a company file or a plate is only words.
    pub fn opens(&self) -> Option<Opens> {
        if let Some(m) = &self.mo {
            return Some(match m.ten {
                Some(_) => Opens::File(m.duong_dan.clone()),
                None => Opens::Message(m.id_don.to_string(), m.tin),
            });
        }
        let page = self.o.get("dia_chi").and_then(Value::as_str);
        page.filter(|p| p.starts_with("https://"))
            .map(|p| Opens::Web(p.to_owned()))
    }
}

/// A cell for which a piece of evidence says another value than the row has.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Clash {
    /// Of the evidence.
    pub id: i64,
    pub cot: String,
    pub dang_dung: Value,
    pub bang_chung_ghi: Value,
    pub goi: Option<String>,
}

/// A row a person has to look at. One row comes once for each reason.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Wait {
    pub ma: String,
    pub bang: String,
    pub nhan: String,
    pub dong: String,
    pub vi: String,
    pub de_nghi: Vec<ProofLine>,
    pub khac_nhau: Vec<Clash>,
    /// What the store found for a word: `bang_chung` to confirm, or only the case it is in.
    pub goi_y: Value,
    /// What its own column of the source says.
    pub nguon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Waits {
    pub tong: u64,
    pub dong: Vec<Wait>,
}

/// Who did a change, for whom, in which run, by which rule and from what (article 3.9).
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Trace {
    pub ai_lam: Option<String>,
    pub thay_mat: Option<String>,
    pub luot: Option<String>,
    pub luat: Option<String>,
    pub dua_vao: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub id: Value,
    #[serde(deserialize_with = "or_empty")]
    pub luc: String,
    #[serde(deserialize_with = "or_empty")]
    pub may: String,
    #[serde(deserialize_with = "or_empty")]
    pub viec: String,
    #[serde(deserialize_with = "or_empty")]
    pub truoc: Row,
    #[serde(deserialize_with = "or_empty")]
    pub sau: Row,
    /// The change can be undone.
    pub hoan_tac: bool,
    /// An old line found by its name: it may be about another entry with that name.
    pub theo_ten: bool,
    #[serde(flatten)]
    pub vet: Trace,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Log {
    pub lich_su: Vec<Entry>,
}

/// One field that differs: its label, the old and the new value as text.
pub type Diff = (String, String, String);

/// The fields of `after` that differ from `before`, in the order of the columns.
pub fn differences(columns: &[Column], before: &Row, after: &Row) -> Vec<Diff> {
    let of = |r: &Row, k: &str| r.get(k).map(text).unwrap_or_default();
    (columns.iter())
        .filter(|c| after.contains_key(&c.ten))
        .map(|c| (c.nhan.clone(), of(before, &c.ten), of(after, &c.ten)))
        .filter(|(_, a, b)| a != b)
        .collect()
}

/// What was typed in a box of this kind; `None` when it is not a number.
pub fn typed(kind: &str, s: &str) -> Option<Value> {
    let s = s.trim();
    if s.is_empty() {
        return Some(Value::Null);
    }
    match kind {
        "so" => {
            let n = s.replace(',', ".");
            (n.parse::<i64>().ok().map(Value::from)).or_else(|| {
                let f = n.parse::<f64>().ok().filter(|f| f.is_finite())?;
                Some(Value::from(f))
            })
        }
        "co" => Some(Value::Bool(s == "true")),
        _ => Some(s.into()),
    }
}

/// The arguments of one page of a table.
pub fn view_args(table: &str, find: &str, waiting: bool, from: u64) -> Value {
    let mut a = json!({ "hanh_dong": "xem", "bang": table, "gioi_han": PAGE, "tu": from });
    if !find.trim().is_empty() {
        a["tim"] = find.trim().into();
    }
    if waiting {
        a["can_xac_nhan"] = true.into();
    }
    a
}

/// The arguments of one page of the finished orders.
pub fn order_args(find: &str, look: bool, from: u64) -> Value {
    let mut a = json!({ "hanh_dong": "ds", "gioi_han": PAGE, "tu": from });
    if !find.trim().is_empty() {
        a["tim"] = find.trim().into();
    }
    if look {
        a["can_xem"] = true.into();
    }
    a
}

/// One query: the name its answer comes back under, the tool, its arguments.
pub fn query(name: &str, tool: &str, args: Value) -> Value {
    json!({ "khoa": name, "cong_cu": tool, "args": args })
}

/// Stdin of the tab command: the queries, and first the change when there is one.
pub fn ask_stdin(queries: &[Value], change: Option<(&str, Value)>) -> Value {
    let mut v = json!({ "hoi": queries });
    if let Some((tool, args)) = change {
        v["lenh"] = json!({ "cong_cu": tool, "args": args });
    }
    v
}

/// `1–50 / 231`, the rows on the page out of all.
pub fn page_words(from: u64, shown: usize, total: u64) -> String {
    match shown as u64 {
        0 => format!("0 / {total}"),
        n => format!("{}–{} / {total}", from + 1, from + n),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Price {
    pub nhan: String,
    pub cot: Vec<Column>,
    /// One row, or a list of them.
    pub dong: Value,
}

impl Price {
    /// Each row as one line, `Nhãn: giá trị` by the columns.
    pub fn lines(&self) -> Vec<String> {
        let rows = match &self.dong {
            Value::Array(all) => all.iter().collect(),
            one => vec![one],
        };
        (rows.into_iter())
            .map(|r| match r.as_object() {
                Some(r) if !self.cot.is_empty() => {
                    format!("{}: {}", self.nhan, row_words(&self.cot, r))
                }
                _ => format!("{}: {}", self.nhan, summary(r)),
            })
            .collect()
    }
}

/// `Dày: 3 · Khuôn: V16`, the columns that hold something.
pub fn row_words(columns: &[Column], row: &Row) -> String {
    (columns.iter())
        .filter_map(|c| {
            let v = row.get(&c.ten).map(text).filter(|v| !v.is_empty())?;
            Some(format!("{}: {v}", c.nhan))
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The bend numbers of a material and thickness, or of one die, table by table.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Bends {
    pub loai_be: Vec<String>,
    pub nhom: Vec<BendRows>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct BendRows {
    pub bang: String,
    pub nhan: String,
    pub cot: Vec<Column>,
    pub dong: Vec<Row>,
}

/// What hangs on one kind of work.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Related {
    pub quy_chuan: Vec<Value>,
    pub gia: Vec<Price>,
    pub gioi_han: Vec<Value>,
    pub tam: Vec<Value>,
    pub so_tam: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Order {
    pub id: Value,
    /// Its ID in the store, such as `D-DON-0007`.
    pub ma_id: Option<String>,
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    #[serde(deserialize_with = "or_empty")]
    pub khach: String,
    #[serde(deserialize_with = "or_empty")]
    pub ngay_hoan_thanh: String,
    pub so_tam: u64,
    pub so_can_xem: u64,
    pub so_tin: u64,
    #[serde(deserialize_with = "or_empty")]
    pub da_chot: bool,
    #[serde(deserialize_with = "or_empty")]
    pub ghi_chu: String,
    /// Chat files Teams no longer gives.
    #[serde(deserialize_with = "or_empty")]
    pub chat_thieu: Vec<String>,
    /// Errors reported on the order, one ready line each.
    #[serde(deserialize_with = "or_empty")]
    pub loi: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Orders {
    pub tong: u64,
    pub don: Vec<Order>,
}

/// The picture of one plate, cut out of the flat drawing.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Picture {
    #[serde(deserialize_with = "or_empty")]
    pub trang_thai: String,
    /// The name of a file in the folder part `2-Từng tấm`.
    #[serde(deserialize_with = "or_empty")]
    pub tep: String,
    #[serde(deserialize_with = "or_empty")]
    pub ly_do: String,
    /// The order the plate repeats.
    pub don_goc: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureState {
    Cut,
    /// Only cut: no picture of its own, the drawing is the order's S or A file.
    CutOnly,
    /// A person looked at it and accepted it.
    Seen,
    /// Why a person has to look.
    Look(String),
    /// The order code it is taken from.
    From(String),
    Other(String),
}

impl Picture {
    pub fn state(&self) -> PictureState {
        let from = text(&self.don_goc);
        match self.trang_thai.as_str() {
            _ if !from.is_empty() => PictureState::From(from),
            "can_xem" => PictureState::Look(self.ly_do.clone()),
            "da_tach" => PictureState::Cut,
            "da_xem" => PictureState::Seen,
            "chi_cat" => PictureState::CutOnly,
            other => PictureState::Other(other.to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Step {
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    pub so_luong: Value,
    pub chieu_dai: Value,
    pub thong_so: Value,
    #[serde(deserialize_with = "or_empty")]
    pub nguon: String,
}

impl Step {
    /// `Bẻ × 2 · 500 mm`, what is known only.
    pub fn words(&self) -> String {
        let mut s = self.ten.clone();
        let n = text(&self.so_luong);
        if !n.is_empty() {
            s = format!("{s} × {n}");
        }
        let long = text(&self.chieu_dai);
        if !long.is_empty() {
            s = format!("{s} · {long} mm");
        }
        match summary(&self.thong_so) {
            more if more.is_empty() => s,
            more => format!("{s} · {more}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Piece {
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    pub vat_lieu: Value,
    pub do_day: Value,
    pub x: Value,
    pub y: Value,
    pub so_luong: Value,
    #[serde(deserialize_with = "or_empty")]
    pub hinh: Picture,
    #[serde(deserialize_with = "or_empty")]
    pub cong_doan: Vec<Step>,
    /// How the flat size fits the sheets in stock.
    pub kho: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct OrderFile {
    /// The folder part, `1-…` to `5-…`.
    pub phan: Value,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    pub dung_luong: Value,
    #[serde(deserialize_with = "or_empty")]
    pub duong_dan: String,
    #[serde(deserialize_with = "or_empty")]
    pub loai: String,
}

/// The five folder parts of an order, as the store lays them out.
pub const PARTS: [&str; 5] = [
    "1-Bản vẽ khách",
    "2-Từng tấm",
    "3-File gốc",
    "4-Chat",
    "5-Bản cũ",
];

/// The files under their folder part; a part the list above lacks keeps its own name, last.
pub fn by_part(files: &[OrderFile]) -> Vec<(String, Vec<&OrderFile>)> {
    let heading = |f: &OrderFile| {
        let p = text(&f.phan);
        let known = PARTS.iter().find(|k| p.chars().next() == k.chars().next());
        known.map_or(p, |k| (*k).to_owned())
    };
    let mut all: Vec<(String, Vec<&OrderFile>)> = Vec::new();
    for f in files {
        let h = heading(f);
        match all.iter_mut().find(|(k, _)| *k == h) {
            Some((_, list)) => list.push(f),
            None => all.push((h, vec![f])),
        }
    }
    all.sort_by_key(|(h, _)| (!PARTS.contains(&h.as_str()), h.clone()));
    all
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Message {
    /// Its place in the chat, from 0, that evidence names; an older store does not say it.
    pub stt: Option<i64>,
    #[serde(deserialize_with = "or_empty")]
    pub luc: String,
    #[serde(deserialize_with = "or_empty")]
    pub nguoi: String,
    #[serde(deserialize_with = "or_empty")]
    pub chu: String,
    pub tep: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Detail {
    pub don: Order,
    pub tam: Vec<Piece>,
    pub tep: Vec<OrderFile>,
    pub chat: Vec<Message>,
    /// Who locked and unlocked the order.
    pub lich_su: Vec<Entry>,
}

impl Detail {
    /// The path of a plate's picture: the file of that name among the plates' own files.
    pub fn picture_path(&self, p: &Picture) -> Option<String> {
        let file = (self.tep.iter()).find(|f| f.ten == p.tep && text(&f.phan).starts_with('2'))?;
        Some(file.duong_dan.clone())
    }

    /// The drawing of a plate that is only cut: the S file of the order, else the A file.
    pub fn cut_drawing(&self) -> Option<(char, String)> {
        [('S', "dxf_s"), ('A', "dxf_a")]
            .into_iter()
            .find_map(|(name, kind)| {
                let file =
                    (self.tep.iter()).find(|f| f.loai == kind && text(&f.phan).starts_with('3'))?;
                Some((name, file.duong_dan.clone()))
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Hit {
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    pub id_don: Value,
    #[serde(deserialize_with = "or_empty")]
    pub luc: String,
    #[serde(deserialize_with = "or_empty")]
    pub nguoi: String,
    #[serde(deserialize_with = "or_empty")]
    pub chu: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Hits {
    pub tin: Vec<Hit>,
    pub cat_bot: bool,
}

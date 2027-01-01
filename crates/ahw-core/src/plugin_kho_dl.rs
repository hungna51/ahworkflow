//! G21: what the tab "Kho dữ liệu" asks the store (`kho-don`, `bang-kho`, `vector`) and what it gets.
//! The envelope of the answers is that of the knowledge store, see `plugin_kho`.

use std::hash::{DefaultHasher, Hash, Hasher};

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::plugin_kho_du::{answer, or_empty, query, text};

/// Reads any table of the store.
pub const TABLES: &str = "bang-kho";
pub const VECTOR: &str = "vector";
/// The customers' drawings by company and name.
pub const DRAWINGS: &str = "ban-ve";
/// Orders shown at a time.
pub const LIST: u64 = 60;
pub const PLATES: u64 = 100;
/// What finds the orders without a month or without a company.
const NONE: &str = "khong";

/// The data store tab of a plugin: its command ends with `tab kho-du-lieu`.
pub fn is_data_command(command: &[String]) -> bool {
    matches!(command, [.., tab, kho] if tab == "tab" && kho == "kho-du-lieu")
}

/// One question. Its name comes from what it asks, so an answer kept under it stays right.
pub fn ask(tool: &str, args: Value) -> Value {
    let mut h = DefaultHasher::new();
    args.to_string().hash(&mut h);
    query(&format!("{tool}:{:x}", h.finish()), tool, args)
}

/// The answer to `question`, read as `T`.
pub fn got<T: DeserializeOwned>(
    data: &serde_json::Map<String, Value>,
    question: &Value,
) -> Option<T> {
    answer(data, question["khoa"].as_str()?)
}

/// Which orders of the tree are listed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Branch {
    #[default]
    All,
    /// A plate waits for a person.
    Look,
    /// Not locked yet.
    Open,
    /// An error was once reported on it.
    Faulty,
    /// `2026-12`; `None`: no day is written.
    Month(Option<String>),
    /// A level 1 company with its branches; `None`: no company is written.
    Firm(Option<String>),
    /// A branch of a company.
    Sub(String, String),
}

/// The arguments of one page of the orders of a branch.
pub fn order_args(branch: &Branch, find: &str, page: u64) -> Value {
    let mut a = json!({ "hanh_dong": "ds", "gioi_han": LIST, "tu": page * LIST });
    if !find.trim().is_empty() {
        a["tim"] = find.trim().into();
    }
    match branch {
        Branch::All => {}
        Branch::Look => a["can_xem"] = true.into(),
        Branch::Open => a["chua_chot"] = true.into(),
        Branch::Faulty => a["tung_loi"] = true.into(),
        Branch::Month(m) => a["thang"] = m.as_deref().unwrap_or(NONE).into(),
        Branch::Firm(c) => a["khach"] = c.as_deref().unwrap_or(NONE).into(),
        Branch::Sub(c, sub) => {
            a["khach"] = c.as_str().into();
            a["khach_2"] = sub.as_str().into();
        }
    }
    a
}

/// How many orders each branch has.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Counts {
    pub tong: u64,
    pub can_xem: u64,
    pub chua_chot: u64,
    /// `None`: an older store does not count them, and cannot list them alone.
    pub tung_loi: Option<u64>,
    pub thang: Vec<Month>,
    pub cong_ty: Vec<Firm>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Month {
    pub thang: Option<String>,
    pub so: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Firm {
    pub ten: Option<String>,
    pub so: u64,
    pub con: Vec<Firm>,
}

impl Counts {
    pub fn of(&self, branch: &Branch) -> u64 {
        let firm = |c: &Option<String>| self.cong_ty.iter().find(|f| f.ten == *c);
        match branch {
            Branch::All => self.tong,
            Branch::Look => self.can_xem,
            Branch::Open => self.chua_chot,
            Branch::Faulty => self.tung_loi.unwrap_or(0),
            Branch::Month(m) => (self.thang.iter().find(|t| t.thang == *m)).map_or(0, |t| t.so),
            Branch::Firm(c) => firm(c).map_or(0, |f| f.so),
            Branch::Sub(c, sub) => firm(&Some(c.clone()))
                .and_then(|f| f.con.iter().find(|s| s.ten.as_ref() == Some(sub)))
                .map_or(0, |s| s.so),
        }
    }

    /// The years with their orders, the last one first; none while all are of one year.
    pub fn years(&self) -> Vec<(String, u64)> {
        let mut all: Vec<(String, u64)> = vec![];
        for m in &self.thang {
            let Some(year) = m.thang.as_deref().and_then(|t| t.get(..4)) else {
                continue;
            };
            match all.iter_mut().find(|y| y.0 == year) {
                Some(y) => y.1 += m.so,
                None => all.push((year.to_owned(), m.so)),
            }
        }
        if all.len() < 2 { vec![] } else { all }
    }
}

/// `2026-12` as a person writes it.
pub fn month_words(m: &str) -> String {
    match m.split_once('-') {
        Some((y, m)) => format!("{m}/{y}"),
        None => m.to_owned(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Plates {
    pub tong: u64,
    pub tam: Vec<Plate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Plate {
    pub id_don: Value,
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    #[serde(deserialize_with = "or_empty")]
    pub khach: String,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    #[serde(deserialize_with = "or_empty")]
    pub vat_lieu: String,
    pub do_day: Value,
    pub x: Value,
    pub y: Value,
    pub so_luong: Value,
    /// Its order once had an error.
    #[serde(deserialize_with = "or_empty")]
    pub tung_loi: bool,
}

/// What a person typed as a number; `Err` when it is none.
fn number(s: &str) -> Result<Option<f64>, ()> {
    match s.trim() {
        "" => Ok(None),
        s => (s.replace(',', ".").parse().ok())
            .filter(|n: &f64| n.is_finite())
            .map(Some)
            .ok_or(()),
    }
}

/// The search for plates; `None` while a thickness is not a number.
pub fn plate_args(material: &str, from: &str, to: &str, firm: &str) -> Option<Value> {
    let mut a = json!({ "hanh_dong": "tim-tam", "vat_lieu": material.trim(), "khach": firm.trim(), "gioi_han": PLATES });
    for (key, typed) in [("day_tu", from), ("day_den", to)] {
        if let Some(n) = number(typed).ok()? {
            a[key] = n.into();
        }
    }
    Some(a)
}

/// `s` in pieces, those that are `find` marked.
pub fn mark(s: &str, find: &str) -> Vec<(bool, String)> {
    let low = |c: char| c.to_lowercase().next().unwrap_or(c);
    let all: Vec<char> = s.chars().collect();
    let find: Vec<char> = find.trim().chars().map(low).collect();
    let mut out: Vec<(bool, String)> = vec![];
    let mut i = 0;
    while i < all.len() {
        let here = !find.is_empty()
            && all.len() - i >= find.len()
            && find.iter().zip(&all[i..]).all(|(f, c)| *f == low(*c));
        let n = if here { find.len() } else { 1 };
        let piece: String = all[i..i + n].iter().collect();
        match out.last_mut().filter(|l| !l.0 && !here) {
            Some(l) => l.1.push_str(&piece),
            None => out.push((here, piece)),
        }
        i += n;
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Tables {
    pub bang: Vec<TableName>,
    pub noi: Vec<Joint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct TableName {
    pub bang: String,
    pub ten: String,
    /// `don`, `tri_thuc`, `gia` or `bang_chung`.
    pub nhom: String,
    pub so_dong: u64,
}

/// A column that names a row of another table.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Joint {
    pub tu: String,
    pub cot: String,
    pub den: String,
    pub cot_den: String,
}

impl Tables {
    pub fn table(&self, name: &str) -> Option<&TableName> {
        self.bang.iter().find(|b| b.bang == name)
    }

    pub fn rows(&self, name: &str) -> Option<u64> {
        self.table(name).map(|b| b.so_dong)
    }

    pub fn linked(&self, from: &str, to: &str) -> bool {
        self.noi.iter().any(|n| n.tu == from && n.den == to)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct TableColumns {
    pub cot: Vec<TableColumn>,
    /// What this table points at.
    pub toi: Vec<Joint>,
    /// What points at it.
    pub den: Vec<Joint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct TableColumn {
    pub cot: String,
    pub ten: String,
    #[serde(deserialize_with = "or_empty")]
    pub kieu: String,
    #[serde(deserialize_with = "or_empty")]
    pub khoa: bool,
    pub noi: Option<TableName>,
    pub trong: u64,
}

impl TableColumn {
    pub fn is_number(&self) -> bool {
        let kind = self.kieu.to_uppercase();
        !kind.contains('[')
            && ["INT", "DOUBLE", "FLOAT", "DECIMAL"]
                .iter()
                .any(|k| kind.contains(k))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct TablePage {
    pub tong: u64,
    pub cot: Vec<TableColumn>,
    pub dong: Vec<Vec<Value>>,
}

/// `1234.5` as it is written here: `1.234,5`.
pub fn vi(n: f64) -> String {
    let s = format!("{}", n.abs());
    let (whole, part) = s.split_once('.').unwrap_or((&s, ""));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if !part.is_empty() {
        out = format!("{out},{part}");
    }
    if n < 0.0 { format!("-{out}") } else { out }
}

/// A cell of a table. A number that names something is left as it is.
pub fn cell(column: &str, v: &Value) -> String {
    match v {
        Value::Bool(b) => if *b { "có" } else { "không" }.to_owned(),
        Value::Number(n) if column != "id" && !column.starts_with("id_") => {
            n.as_f64().map_or_else(|| n.to_string(), vi)
        }
        other => text(other),
    }
}

/// A part of a likeness: `0,91`.
pub fn shown(v: &Value) -> String {
    v.as_f64()
        .map_or_else(String::new, |n| format!("{n:.2}").replace('.', ","))
}

/// A measure as a person writes it, `1,5`.
pub fn measure(v: &Value) -> String {
    v.as_f64().map_or_else(|| text(v), vi)
}

/// Whether the vectors are on, and what each collection holds.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Collections {
    #[serde(deserialize_with = "or_empty")]
    pub bat: bool,
    #[serde(deserialize_with = "or_empty")]
    pub ly_do: String,
    pub bo: Vec<Collection>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Collection {
    pub bo: String,
    pub so: u64,
    pub co_vector: u64,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Records {
    pub tong: u64,
    pub ban_ghi: Vec<Record>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Record {
    #[serde(deserialize_with = "or_empty")]
    pub id: String,
    #[serde(deserialize_with = "or_empty")]
    pub bo: String,
    pub id_don: Value,
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    #[serde(deserialize_with = "or_empty")]
    pub khach: String,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    #[serde(deserialize_with = "or_empty")]
    pub tep: String,
    /// The page in the file.
    pub so: Value,
    #[serde(deserialize_with = "or_empty")]
    pub loai: String,
    #[serde(deserialize_with = "or_empty")]
    pub document: String,
    /// `ai`: read from a picture, only good for searching.
    #[serde(deserialize_with = "or_empty")]
    pub document_nguon: String,
    #[serde(deserialize_with = "or_empty")]
    pub vat_lieu: String,
    pub do_day: Value,
    pub dai: Value,
    pub rong: Value,
    #[serde(deserialize_with = "or_empty")]
    pub ngay: String,
    /// The first message of a piece of chat.
    pub stt: Option<i64>,
    #[serde(deserialize_with = "or_empty")]
    pub anh: bool,
    #[serde(deserialize_with = "or_empty")]
    pub co_vector: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Whole {
    #[serde(flatten)]
    pub ban_ghi: Record,
    #[serde(deserialize_with = "or_empty")]
    pub vec: Vec<f64>,
    #[serde(deserialize_with = "or_empty")]
    pub hinh_hoc: Vec<f64>,
    pub cad: Option<Cad>,
    /// A store from before says nothing of it.
    pub gia_cong: Option<Work>,
    #[serde(deserialize_with = "or_empty")]
    pub duong_dan: String,
}

/// The kinds of work a person can choose for a plate, in the order of the store. None of them: it is only cut.
pub const WORK_KINDS: [&str; 8] = [
    "Cuộn", "Nón", "Kakumaru", "Pitchi", "Bẻ", "Vát", "Tarô", "Sara",
];
/// The group of the plates whose work nobody knows yet.
pub const UNCLEAR: &str = "Chưa rõ";

/// What is done to a plate, and how that is known.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Work {
    pub loai: Vec<String>,
    #[serde(deserialize_with = "or_empty")]
    pub vi: String,
    pub chua_ro: Option<String>,
}

/// The page of our own PDF that a plate is on, as a PDF.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Sheet {
    #[serde(deserialize_with = "or_empty")]
    pub b64: String,
}

/// The plates that wait for a person to say their work, those of one order together.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Unclear {
    pub tong: u64,
    pub tam: Vec<UnclearPlate>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct UnclearPlate {
    /// The ID of its record.
    pub id: String,
    pub id_don: Value,
    #[serde(deserialize_with = "or_empty")]
    pub ma: String,
    #[serde(deserialize_with = "or_empty")]
    pub khach: String,
    #[serde(deserialize_with = "or_empty")]
    pub ten_tam: String,
    #[serde(deserialize_with = "or_empty")]
    pub vat_lieu: String,
    pub do_day: Value,
    pub anh: bool,
    #[serde(deserialize_with = "or_empty")]
    pub vi_sao: String,
}

/// The numbers read from a CAD file.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Cad {
    pub so_lo: Value,
    pub lo: Value,
    pub so_be: Value,
    pub be: Value,
    pub kich: Value,
    /// Which lines are bends is known.
    pub be_ro: Value,
    pub khong_ro: Value,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Found {
    pub ket_qua: Vec<Similar>,
}

/// The customers' drawings by name.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Drawings {
    pub tong: u64,
    pub ban_ve: Vec<Drawing>,
    pub cong_ty: Vec<Firm>,
    pub dem: DrawingCounts,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct DrawingCounts {
    pub tong_ten: u64,
    /// Files whose name nobody can tell.
    pub chua_ro: u64,
}

/// One drawing: the files of a company with the same name.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Drawing {
    pub id: String,
    /// `None`: not known; the file stands alone.
    pub ten: Option<String>,
    #[serde(deserialize_with = "or_empty")]
    pub khach: String,
    pub tep: String,
    /// The name is the number of a building site, so it holds for one lot only.
    pub cong_trinh: bool,
    pub so_don: u64,
    pub don: Vec<DrawingOrder>,
    #[serde(deserialize_with = "or_empty")]
    pub ngay: String,
    pub so_tep: u64,
    pub pdf: bool,
    pub cad: bool,
}

impl Drawing {
    pub fn name(&self) -> &str {
        self.ten.as_deref().unwrap_or(&self.tep)
    }
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct DrawingOrder {
    pub id: Value,
    pub ma: String,
    #[serde(deserialize_with = "or_empty")]
    pub ngay: String,
    /// The file as this order names it.
    #[serde(deserialize_with = "or_empty")]
    pub tep: String,
    #[serde(deserialize_with = "or_empty")]
    pub duong_dan: String,
}

/// A drawing with its versions.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct WholeDrawing {
    #[serde(flatten)]
    pub ban_ve: Drawing,
    /// Oldest first; one content once.
    pub ban: Vec<Version>,
    pub gan_giong: Vec<NearName>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Version {
    pub id_don: Value,
    pub phan: String,
    pub tep: String,
    /// `pdf` or `cad`.
    pub loai: String,
    /// Every name in the file, `;` between them.
    pub ten: String,
    #[serde(deserialize_with = "or_empty")]
    pub nguon: String,
    pub nguoi_sua: bool,
    /// Replaced, ordered again; empty for the first one.
    #[serde(deserialize_with = "or_empty")]
    pub kieu: String,
    #[serde(deserialize_with = "or_empty")]
    pub ngay: String,
    pub don: Vec<DrawingOrder>,
    /// Said beside a CAD file.
    #[serde(deserialize_with = "or_empty")]
    pub nhac: String,
    /// The pages with a small picture, by the names `vector` has for them.
    #[serde(deserialize_with = "or_empty")]
    pub trang: Vec<String>,
}

impl Version {
    /// What finds the drawing this file is in, whatever its name is now.
    pub fn file_id(&self) -> String {
        format!("?|{}|{}/{}", text(&self.id_don), self.phan, self.tep)
    }
}

/// A drawing whose name differs by a letter or two; the machine does not join them.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct NearName {
    pub id: String,
    pub ten: String,
    pub so_don: u64,
}

/// The small picture of a record.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Picture {
    pub mime: String,
    pub b64: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Similar {
    pub ban_ghi: Record,
    pub diem: f64,
    #[serde(deserialize_with = "or_empty")]
    pub vi_sao: Why,
    #[serde(deserialize_with = "or_empty")]
    pub doi_xung: bool,
    /// Its order once had an error.
    #[serde(deserialize_with = "or_empty")]
    pub tung_loi: bool,
}

/// The parts of a likeness, 0 to 1; `null` where one of the two has nothing to compare.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Why {
    pub hinh: Value,
    pub chu: Value,
    pub hinh_hoc: Value,
    pub vat_lieu: Value,
    pub do_day: Value,
    pub kho: Value,
}

/// Two numbers that are the same to the store.
pub fn same(v: &Value) -> Option<bool> {
    v.as_f64().map(|n| n >= 0.995)
}

impl Similar {
    pub fn percent(&self) -> u32 {
        (self.diem.clamp(0.0, 1.0) * 100.0).round() as u32
    }

    /// `hình 0,91 · cùng vật liệu · dày 1`: `thickness` is that of the record compared with.
    pub fn why(&self, thickness: &Value) -> String {
        let w = &self.vi_sao;
        let mut all: Vec<String> = vec![];
        for (name, v) in [
            ("hình", &w.hinh),
            ("hình học", &w.hinh_hoc),
            ("chữ", &w.chu),
        ] {
            if !v.is_null() {
                all.push(format!("{name} {}", shown(v)));
            }
        }
        if let Some(same) = same(&w.vat_lieu) {
            all.push(
                if same {
                    "cùng vật liệu"
                } else {
                    "khác vật liệu"
                }
                .into(),
            );
        }
        let (mine, its) = (measure(thickness), measure(&self.ban_ghi.do_day));
        match same(&w.do_day) {
            Some(true) => all.push(format!("dày {its}")),
            Some(false) => all.push(format!("dày {mine} và {its}")),
            None => {}
        }
        match same(&w.kho) {
            Some(true) => all.push("cùng khổ".into()),
            Some(false) => all.push(format!("khổ {}", shown(&w.kho))),
            None => {}
        }
        if self.doi_xung {
            all.push("đối xứng".into());
        }
        all.join(" · ")
    }
}

/// An order code, a plate name or an ID, not words that describe a plate.
pub fn is_code(s: &str) -> bool {
    let s = s.trim();
    s.starts_with("D-")
        || (s.chars().take_while(char::is_ascii_digit).count() >= 5
            && !s.contains(char::is_whitespace))
}

/// The points of a collection and how they hang together.
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Map {
    pub tong: u64,
    pub diem: Vec<Point>,
    pub canh: Vec<Edge>,
    pub nhom: Vec<Cluster>,
    /// What the groups go by: `gia_cong`, `khach`, `giong`. A store from before says nothing.
    #[serde(deserialize_with = "or_empty")]
    pub nhom_theo: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Point {
    #[serde(deserialize_with = "or_empty")]
    pub id: String,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    pub id_don: Value,
    /// The group by its place in `nhom`, or by its name.
    pub nhom: Value,
    /// The large point it hangs on.
    pub noi: Option<String>,
    /// How many orders it stands for; 0 where a point is one record.
    pub co: u64,
    /// Where it stands among the points of its large one, -100 to 100, when all are drawn.
    pub o: Option<[i32; 3]>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Edge {
    pub a: usize,
    pub b: usize,
    /// `don`: same order, `goc`: made after it, `giong`: only alike.
    pub loai: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Cluster {
    /// The kind of work a group of plates is of.
    #[serde(deserialize_with = "or_empty")]
    pub ho: String,
    #[serde(deserialize_with = "or_empty")]
    pub ten: String,
    pub so: u64,
}

impl Map {
    pub fn group(&self, p: &Point) -> Option<usize> {
        match &p.nhom {
            Value::Number(n) => n.as_u64().map(|n| n as usize),
            Value::String(s) => self.nhom.iter().position(|g| g.ten == *s),
            _ => None,
        }
        .filter(|i| *i < self.nhom.len())
    }

    /// The names of the large points.
    pub fn hubs(&self) -> Vec<&str> {
        let mut all: Vec<&str> = vec![];
        for n in self.diem.iter().filter_map(|p| p.noi.as_deref()) {
            if !all.contains(&n) {
                all.push(n);
            }
        }
        all
    }

    pub fn points(&self) -> usize {
        self.diem.len() + self.hubs().len()
    }

    pub fn lines(&self) -> usize {
        self.canh.len() + self.diem.iter().filter(|p| p.noi.is_some()).count()
    }

    /// How many points hang on a large one, and of which groups, the largest first.
    pub fn hangs_on(&self, hub: &str) -> (usize, Vec<(String, usize)>) {
        let mine: Vec<&Point> = (self.diem.iter())
            .filter(|p| p.noi.as_deref() == Some(hub))
            .collect();
        let mut by: Vec<(String, usize)> = (self.nhom.iter().enumerate())
            .map(|(i, g)| {
                let n = mine.iter().filter(|p| self.group(p) == Some(i)).count();
                (g.ten.clone(), n)
            })
            .filter(|g| g.1 > 0)
            .collect();
        by.sort_by_key(|g| std::cmp::Reverse(g.1));
        (mine.len(), by)
    }
}

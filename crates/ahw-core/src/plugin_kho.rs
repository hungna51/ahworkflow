//! G18c: the knowledge store screen of a plugin (view `kho_tri_thuc`): words nobody explained yet,
//! materials, customers in two levels with their own standards, order relations, a plate lookup and
//! the history. The plugin owns the data; every change is a new run of the tab's own command.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::plugin_tab::TabError;

/// A spelling in the orders that fits no material.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Word {
    pub cach_viet: String,
    pub so_tam: i64,
    pub don_vi_du: Vec<String>,
    /// Materials with a close name, three at most. Only shown: a person decides.
    pub goi_y: Vec<Hint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Hint {
    pub ten: String,
    pub ly_do: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Material {
    pub ten: String,
    pub mac: Option<String>,
    pub loai: Option<String>,
    /// Thicknesses in mm, with a space between.
    pub do_day: Option<String>,
    /// `bang`: follows the sheet; `bang_cu`: the sheet no longer has it.
    pub nguon: String,
    pub bi_danh: Vec<String>,
    pub so_tam: i64,
}

impl Material {
    /// The sheet owns its kind and thicknesses.
    pub fn from_sheet(&self) -> bool {
        self.nguon == "bang"
    }

    pub fn left_sheet(&self) -> bool {
        self.nguon == "bang_cu"
    }
}

/// The sheet the materials follow, and how the last read went (G18d). Times are seconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Sheet {
    pub link: String,
    pub luc: i64,
    pub luc_duoc: Option<i64>,
    pub loi: Option<String>,
    /// Materials the sheet lost, when so many that a person must agree.
    pub mat: Option<i64>,
    /// Names left out: they are another spelling of a material here.
    pub bo_qua: Vec<String>,
}

/// A rule of one customer.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Rule {
    pub id: i64,
    pub nhom: String,
    pub noi_dung: String,
    pub can_cu: String,
    pub ngay: String,
    pub may: String,
}

/// A customer; level 2 when `cap_1` names the one it is under.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Company {
    pub ten: String,
    pub cap_1: Option<String>,
    /// Other names merged into this one.
    pub gop: Vec<String>,
    pub so_don: i64,
    pub quy_chuan: Vec<Rule>,
}

impl Company {
    /// Two level 1 customers can each have a level 2 of the same name.
    pub fn id(&self) -> String {
        match &self.cap_1 {
            Some(c) => format!("{c} › {}", self.ten),
            None => self.ten.clone(),
        }
    }

    /// `ten`, at the level of this company, the way the plugin's command takes it.
    pub fn peer(&self, ten: &str) -> Value {
        company(ten, self.cap_1.as_deref())
    }
}

pub fn company(ten: &str, cap_1: Option<&str>) -> Value {
    match cap_1 {
        Some(c) => json!({ "ten": ten, "cap_1": c }),
        None => json!({ "ten": ten }),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Relation {
    pub id_don: i64,
    pub ma: String,
    /// Empty when the relation is about the whole order.
    pub ten_tam: String,
    pub ma_goc: String,
    pub ten_tam_goc: String,
    /// `lap_lai` or `tham_khao`.
    pub loai: String,
    /// `may_doc` (read by the machine, waits for a person), `da_xac_nhan` or `da_bac`.
    pub trang_thai: String,
    /// `co`, `chua_thay` (the original is not loaded) or `chua_ro` (the code fits several orders).
    pub tinh_trang_goc: String,
    pub may: Option<String>,
    pub chu_y: Option<String>,
}

impl Relation {
    pub fn id(&self) -> String {
        format!(
            "{}|{}|{}|{}",
            self.id_don, self.ten_tam, self.ma_goc, self.ten_tam_goc
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Change {
    pub ban: i64,
    /// UTC, as the store wrote it.
    pub luc: String,
    pub may: String,
    pub viec: String,
}

impl Change {
    pub fn at_ms(&self) -> Option<u64> {
        let t = chrono::DateTime::parse_from_rfc3339(&self.luc).ok()?;
        u64::try_from(t.timestamp_millis()).ok()
    }
}

/// A plate found by the lookup.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Plate {
    pub ma: String,
    pub ten: String,
    pub vat_lieu: Option<String>,
    pub vat_lieu_chuan: Option<String>,
    pub do_day: Option<serde_json::Number>,
    pub so_luong: Option<i64>,
    pub khach: Option<String>,
    pub khach_2: Option<String>,
    pub canh_bao: Vec<String>,
}

/// The change just made: `ban` is what an undo names, 0 when it cannot be undone.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Done {
    pub ban: i64,
    pub viec: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Kho {
    pub ban: i64,
    pub tu_la: Vec<Word>,
    pub vat_lieu: Vec<Material>,
    pub cong_ty: Vec<Company>,
    pub quan_he: Vec<Relation>,
    pub lich_su: Vec<Change>,
    /// `None`: the store server has no sheet set.
    pub bang: Option<Sheet>,
    /// `None` until the lookup is asked for.
    pub tam: Option<Vec<Plate>>,
    pub cat_bot: Option<bool>,
    /// Why the store refused the change that was sent; the data is as it was.
    pub loi: Option<String>,
    pub xong: Option<Done>,
}

impl Kho {
    /// The material a spelling stands for.
    pub fn material(&self, written: &str) -> Option<&Material> {
        let w = fold(written);
        let named = self.vat_lieu.iter().find(|m| fold(&m.ten) == w);
        named.or_else(|| (self.vat_lieu.iter()).find(|m| m.bi_danh.iter().any(|b| fold(b) == w)))
    }

    pub fn company(&self, id: &str) -> Option<&Company> {
        self.cong_ty.iter().find(|c| c.id() == id)
    }

    /// Level 2 customers of a level 1.
    pub fn under<'a>(&'a self, c: &'a Company) -> impl Iterator<Item = &'a Company> {
        (self.cong_ty.iter()).filter(|x| c.cap_1.is_none() && x.cap_1.as_ref() == Some(&c.ten))
    }

    /// The level 1 of a level 2 customer.
    pub fn above(&self, c: &Company) -> Option<&Company> {
        let up = c.cap_1.as_deref()?;
        (self.cong_ty.iter()).find(|x| x.cap_1.is_none() && x.ten == up)
    }

    /// Another customer of the same level (and, for level 2, under the same level 1).
    pub fn peer(&self, c: &Company, ten: &str) -> Option<&Company> {
        let w = fold(ten);
        (self.cong_ty.iter()).find(|x| x.cap_1 == c.cap_1 && fold(&x.ten) == w)
    }
}

/// Text as compared: full-width letters as plain ones, one case, single spaces.
/// shortcut: half-width kana stays as it is; use a Unicode NFKC crate if names need it.
pub fn fold(s: &str) -> String {
    let plain: String = s
        .chars()
        .map(|c| match c {
            '\u{ff01}'..='\u{ff5e}' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
            '\u{3000}' => ' ',
            c => c,
        })
        .collect();
    plain
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The knowledge store tab of a plugin: its command ends with `tab kho-tri-thuc`.
pub fn is_kho_command(command: &[String]) -> bool {
    matches!(command, [.., tab, kho] if tab == "tab" && kho == "kho-tri-thuc")
}

/// Whether `stdin` makes the store read the sheet: it may wait 30 s for Google.
pub fn reads_sheet(stdin: &Value) -> bool {
    stdin["lenh"]["args"]["hanh_dong"] == "cap-nhat-bang"
}

/// Stdin that makes one change. `look` keeps the lookup on the screen.
pub fn change_stdin(tool: &str, args: Value, look: Option<Value>) -> Value {
    json!({ "lenh": { "cong_cu": tool, "args": args }, "tra": look })
}

pub(crate) fn kho(obj: &serde_json::Map<String, Value>, at: &str) -> Result<Kho, TabError> {
    serde_json::from_value(Value::Object(obj.clone()))
        .map_err(|e| TabError::Shape(format!("{at}{e}")))
}

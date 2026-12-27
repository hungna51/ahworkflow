//! G18c: the knowledge store screen of a plugin (view `kho_tri_thuc`): words nobody explained yet,
//! materials, customers in two levels with their own standards, order relations, a plate lookup and
//! the history. The plugin owns the data; every change is a new run of the tab's own command.

use serde::Deserialize;
use serde_json::{Value, json};

use crate::plugin_kho_du::or_empty;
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
    /// Its ID in the store with four levels, such as `T-VL-0001`.
    pub ma_id: Option<String>,
    pub ten: String,
    pub mac: Option<String>,
    pub loai: Option<String>,
    /// Thicknesses in mm, with a space between.
    pub do_day: Option<String>,
    /// `bang`: follows the sheet; `bang_cu`: the sheet no longer has it.
    pub nguon: String,
    pub bi_danh: Vec<String>,
    pub so_tam: i64,
    /// Family, surface and cutting mode (G18h); `None`: not written.
    pub ho: Option<String>,
    pub be_mat: Option<String>,
    pub che_do_cat: Option<String>,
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
    /// The step it is about, by name.
    pub cong_doan: Option<String>,
}

/// A customer; level 2 when `cap_1` names the one it is under.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Company {
    /// Its ID in the store, such as `T-KH-0001`, and those of every row it stands for.
    pub ma_id: Option<String>,
    pub cac_ma: Vec<String>,
    /// The name the orders and the plugin's commands use.
    pub ten: String,
    pub cap_1: Option<String>,
    /// The two names to show (G18e). Both empty: the store is older than them.
    pub nhat: Option<String>,
    pub am: Option<String>,
    /// A reading the store suggests for a katakana name without one.
    pub am_goi_y: Option<String>,
    /// Other names merged into this one.
    pub gop: Vec<String>,
    pub so_don: i64,
    pub quy_chuan: Vec<Rule>,
    /// The group it is in, or orders through (G18f).
    pub id_nhom: Option<i64>,
    /// Level 2 in a group: every branch it orders through; `cap_1` is one of them.
    pub qua: Vec<String>,
}

/// Branches of one firm: they share `quy_chuan`. Not a company itself (G18f).
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: i64,
    /// Its ID in the store, such as `T-NCT-0001`.
    pub ma_id: Option<String>,
    pub ten: String,
    pub am: Option<String>,
    /// What every branch name starts with.
    pub phan_chung: String,
    pub thanh_vien: Vec<String>,
    pub so_don: i64,
    /// Orders that do not say their branch.
    pub chua_ro: i64,
    pub quy_chuan: Vec<Rule>,
}

impl Group {
    /// Its row in the list. Company names come from orders and never look like this.
    pub fn row(&self) -> String {
        format!("nhom:{}", self.id)
    }
}

/// What a person has to say about the groups, put off ones last.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct GroupAsks {
    pub don: Vec<OrderAsk>,
    pub cong_ty: Vec<BranchAsk>,
}

/// An order that names only the group: which branch?
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct OrderAsk {
    pub id: i64,
    pub ma: String,
    pub khach: String,
    pub id_nhom: i64,
    pub sau: bool,
}

/// A company whose name starts like the group's: is it a branch?
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct BranchAsk {
    pub ten: String,
    pub id_nhom: i64,
    pub sau: bool,
}

impl Company {
    /// Two level 1 customers can each have a level 2 of the same name.
    pub fn id(&self) -> String {
        match &self.cap_1 {
            Some(c) => format!("{c} › {}", self.ten),
            None => self.ten.clone(),
        }
    }

    /// The name in bold: the Japanese one, else the reading.
    pub fn shown(&self) -> &str {
        (self.nhat.as_deref())
            .or(self.am.as_deref())
            .unwrap_or(&self.ten)
    }

    /// Every name a person may type for it.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        let two = [self.nhat.as_deref(), self.am.as_deref()];
        ([self.ten.as_str()].into_iter())
            .chain(two.into_iter().flatten())
            .chain(self.gop.iter().map(String::as_str))
    }

    /// `typed` is one of its names, whatever the legal form and marks around it.
    pub fn is_called(&self, typed: &str) -> bool {
        let w = short(typed);
        !w.is_empty() && self.names().any(|n| short(n) == w)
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

/// The company list of the price database, and how the last read went (G18e). Times are seconds
/// since 1970.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct CompanySource {
    pub luc: i64,
    pub luc_duoc: Option<i64>,
    pub loi: Option<String>,
    /// Companies the database lost, when so many that a person must agree.
    pub mat: Option<i64>,
    /// Companies it had at the last good read.
    pub so: i64,
    /// Companies that may be one the store has, the ones put off last.
    pub hoi: Vec<Ask>,
}

/// Is this company of the database one of `giong`?
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Ask {
    /// Its key in the database.
    pub am: String,
    pub nhat: Option<String>,
    pub giong: Vec<Like>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Like {
    pub ten: String,
    pub cap_1: Option<String>,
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
    #[serde(flatten)]
    pub vet: crate::plugin_kho_du::Trace,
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
    /// The group of `khach`; without `khach` the branch is not known.
    pub nhom: Option<String>,
    pub canh_bao: Vec<String>,
    /// Its order once had an error.
    #[serde(deserialize_with = "or_empty")]
    pub tung_loi: bool,
}

/// The change just made: `ban` is what an undo names, 0 when it cannot be undone.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Done {
    /// The server sends `null` for the one of the two that a tool does not have.
    #[serde(deserialize_with = "or_empty")]
    pub ban: i64,
    #[serde(deserialize_with = "or_empty")]
    pub viec: String,
    /// A change of the data tables is undone by its history id, not by a version (G18h).
    #[serde(deserialize_with = "or_empty")]
    pub su: i64,
    /// The ID of an added row; an older store does not say it (G26).
    #[serde(deserialize_with = "or_empty")]
    pub ma_id: String,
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
    /// `None`: the store server has no price database set.
    pub nguon_ct: Option<CompanySource>,
    pub nhom_ct: Vec<Group>,
    pub cho_nhom: GroupAsks,
    /// `None` until the lookup is asked for.
    pub tam: Option<Vec<Plate>>,
    pub cat_bot: Option<bool>,
    /// Why the store refused the change that was sent; the data is as it was.
    pub loi: Option<String>,
    /// The boxes that refusal is about; those of the evidence as `bang_chung.ngay`.
    pub loi_o: Vec<String>,
    pub xong: Option<Done>,
    /// The sheet was copied once: the daily update is off and its materials are edited here (G18h).
    pub bang_tat: bool,
    /// Set on a light answer: the results of the queries that were asked, by name. It holds nothing
    /// else of the store (G18h).
    pub hoi: Option<serde_json::Map<String, Value>>,
}

impl Kho {
    /// The store gives companies an ID; from then on it keeps the history by ID and finds blank cells.
    pub fn by_id(&self) -> bool {
        self.cong_ty.iter().any(|c| c.ma_id.is_some())
    }

    /// A light answer over the screen before it: the lists stay, the answers are the new ones.
    pub fn over(self, old: Kho) -> Kho {
        if self.hoi.is_none() {
            return self;
        }
        Kho {
            hoi: self.hoi,
            loi: self.loi,
            loi_o: self.loi_o,
            xong: self.xong,
            ..old
        }
    }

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
        (self.cong_ty.iter()).filter(|x| {
            c.cap_1.is_none() && (x.cap_1.as_ref() == Some(&c.ten) || x.qua.contains(&c.ten))
        })
    }

    /// The group with this row.
    pub fn group(&self, row: &str) -> Option<&Group> {
        self.nhom_ct.iter().find(|g| g.row() == row)
    }

    pub fn group_of(&self, c: &Company) -> Option<&Group> {
        self.nhom_ct.iter().find(|g| Some(g.id) == c.id_nhom)
    }

    pub fn members<'a>(&'a self, g: &'a Group) -> impl Iterator<Item = &'a Company> {
        (self.cong_ty.iter()).filter(|c| c.id_nhom == Some(g.id) && c.cap_1.is_none())
    }

    /// Level 2 customers that order through a branch of the group.
    pub fn through<'a>(&'a self, g: &'a Group) -> impl Iterator<Item = &'a Company> {
        (self.cong_ty.iter()).filter(|c| c.id_nhom == Some(g.id) && c.cap_1.is_some())
    }

    /// The level 1 of a level 2 customer.
    pub fn above(&self, c: &Company) -> Option<&Company> {
        let up = c.cap_1.as_deref()?;
        (self.cong_ty.iter()).find(|x| x.cap_1.is_none() && x.ten == up)
    }

    /// Another customer of the same level (and, for level 2, under the same level 1).
    pub fn peer(&self, c: &Company, ten: &str) -> Option<&Company> {
        let w = fold(ten);
        let mut same = self.cong_ty.iter().filter(|x| x.cap_1 == c.cap_1);
        let exact = same.clone().find(|x| fold(&x.ten) == w);
        exact.or_else(|| same.find(|x| x.is_called(ten)))
    }
}

/// Text as compared: full-width and half-width forms as plain ones, one case, single spaces.
pub fn fold(s: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfkc()
        .normalize(s)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The same without marks on Latin letters, spaces and hyphens: how the search across the store reads.
pub fn loose(s: &str) -> String {
    icu_normalizer::DecomposingNormalizerBorrowed::new_nfd()
        .normalize(&fold(s))
        .chars()
        // A dakuten stays: it makes another letter.
        .filter(|c| {
            !(('\u{300}'..='\u{36f}').contains(c)
                || c.is_whitespace()
                || matches!(c, '-' | '−' | '‐' | '‑' | '–' | '—' | '―'))
        })
        .map(|c| if c == 'đ' { 'd' } else { c })
        .collect()
}

/// A company name without its legal form, polite words, spaces and marks: the rule of the CSV tab of
/// OHTA Tool, which the store uses too.
pub fn short(name: &str) -> String {
    let name = fold(name);
    let mut s = name.strip_suffix('様').unwrap_or(&name).to_owned();
    for drop in [
        "株式会社",
        "有限会社",
        "合同会社",
        "(株)",
        "(有)",
        "(同)",
        "御中",
    ] {
        s = s.replace(drop, "");
    }
    s.retain(|c| !c.is_whitespace() && !"・,.-_'’".contains(c));
    s
}

/// The knowledge store tab of a plugin: its command ends with `tab kho-tri-thuc`.
pub fn is_kho_command(command: &[String]) -> bool {
    matches!(command, [.., tab, kho] if tab == "tab" && kho == "kho-tri-thuc")
}

/// Whether `stdin` makes the store read the sheet or the price database: it may wait 30 s for them.
pub fn reads_sheet(stdin: &Value) -> bool {
    let what = &stdin["lenh"]["args"]["hanh_dong"];
    what == "cap-nhat-bang" || what == "cap-nhat-nguon"
}

/// Stdin that makes one change. `look` keeps the lookup on the screen.
pub fn change_stdin(tool: &str, args: Value, look: Option<Value>) -> Value {
    json!({ "lenh": { "cong_cu": tool, "args": args }, "tra": look })
}

pub(crate) fn kho(obj: &serde_json::Map<String, Value>, at: &str) -> Result<Kho, TabError> {
    serde_json::from_value(Value::Object(obj.clone()))
        .map_err(|e| TabError::Shape(format!("{at}{e}")))
}

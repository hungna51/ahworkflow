//! G18i M1: where everything of the knowledge store stands: seven tabs, the sections of each, and the
//! branches of a section. The counts of the tree come from the same rows as the list beside it.

use ahw_core::plugin_kho::{Kho, fold};
use ahw_core::plugin_kho_du::{
    DATA, ORDERS, PLATE_PRICES, PRICE_KINDS, Row, SEEN, Table, Tables, answer, query, text,
};
use ahw_core::plugin_kho_loi::{CHECKED_RULES, CHECKLIST, FAULT_GROUPS, FAULTS, SHEET_LINES};
use dioxus::prelude::*;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

use crate::plugin_kho::{SMALL, Tab, found, full_name};
use crate::plugin_kho_skill::Skills;
use crate::strings::t;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Stuff,
    Sales,
    Faults,
    Prices,
    Words,
    Skills,
    Levels,
}

pub(crate) const TABS: [Part; 7] = [
    Part::Stuff,
    Part::Sales,
    Part::Faults,
    Part::Prices,
    Part::Words,
    Part::Skills,
    Part::Levels,
];

impl Part {
    pub fn id(self) -> &'static str {
        match self {
            Part::Stuff => "kho-tab-vl",
            Part::Sales => "kho-tab-kh",
            Part::Faults => "kho-tab-loi",
            Part::Prices => "kho-tab-gia",
            Part::Words => "kho-tab-tn",
            Part::Skills => "kho-tab-sk",
            Part::Levels => "kho-tab-cap",
        }
    }

    pub fn title(self) -> &'static str {
        t(match self {
            Part::Stuff => "kho.part_stuff",
            Part::Sales => "kho.part_sales",
            Part::Faults => "kho.part_faults",
            Part::Prices => "kho.part_prices",
            Part::Words => "kho.part_words",
            Part::Skills => "kho.part_skills",
            Part::Levels => "kho.part_levels",
        })
    }

    /// The first one opens with the tab.
    pub fn secs(self) -> &'static [Sec] {
        match self {
            Part::Stuff => &[Sec::Materials, Sec::Dies, Sec::Bends, Sec::Works],
            Part::Sales => &[Sec::Firms, Sec::Orders, Sec::Cases],
            Part::Faults => &[Sec::Faults, Sec::Common, Sec::Checklist, Sec::Checks],
            Part::Prices => &[Sec::Prices],
            Part::Words => &[Sec::Waiting, Sec::Terms],
            Part::Skills => &[Sec::Skills],
            Part::Levels => &[Sec::Levels],
        }
    }

    /// Its sections are one row of buttons above the page, not a tree beside it.
    pub fn is_flat(self) -> bool {
        matches!(self, Part::Faults | Part::Levels)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sec {
    Materials,
    Dies,
    Bends,
    Works,
    Firms,
    Orders,
    Cases,
    Faults,
    /// The groups of the errors, the most common first.
    Common,
    Checklist,
    /// The standards and how each is checked.
    Checks,
    Prices,
    Waiting,
    Terms,
    Skills,
    Levels,
}

impl Sec {
    pub fn part(self) -> Part {
        (TABS.into_iter())
            .find(|p| p.secs().contains(&self))
            .unwrap_or(Part::Stuff)
    }

    pub fn title(self) -> &'static str {
        t(match self {
            Sec::Materials => "kho.materials",
            Sec::Dies => "kho.dies",
            Sec::Bends => "kho.bend_numbers",
            Sec::Works => "kho.steps",
            Sec::Firms => "kho.companies",
            Sec::Orders => "kho.done_orders",
            Sec::Cases => "kho.cases",
            Sec::Faults => "kho.f_list",
            Sec::Common => "kho.f_common",
            Sec::Checklist => "kho.f_checklist",
            Sec::Checks => "kho.f_checks",
            Sec::Prices => "kho.prices",
            Sec::Waiting => "kho.words",
            Sec::Terms => "kho.terms",
            Sec::Skills => "kho.part_skills",
            Sec::Levels => "kho.part_levels",
        })
    }

    /// The data table whose rows are its records, in every store.
    pub fn table(self) -> Option<&'static str> {
        match self {
            Sec::Dies => Some("khuon"),
            Sec::Works => Some("cong_doan"),
            Sec::Terms => Some("thuat_ngu"),
            Sec::Faults => Some(FAULTS),
            _ => None,
        }
    }

    /// The column of that table the branches are made of.
    pub fn branch_column(self) -> &'static str {
        match self {
            Sec::Dies => "kieu",
            Sec::Prices => "nhanh",
            _ => "nhom",
        }
    }

    /// The others are only a set of tables, whatever the store has.
    pub fn has_records(self) -> bool {
        self.table().is_some()
            || matches!(
                self,
                Sec::Materials | Sec::Firms | Sec::Orders | Sec::Waiting
            )
    }

    /// The kinds of name its branches are in the table of side names: branch, branch of a branch.
    fn name_kinds(self) -> [&'static str; 2] {
        match self {
            Sec::Materials => ["Nhóm vật liệu", "Mác"],
            Sec::Dies => ["Kiểu khuôn", ""],
            Sec::Works => ["Nhóm công đoạn", ""],
            Sec::Prices => ["Nhánh giá", ""],
            _ => ["", ""],
        }
    }
}

/// The table of the holes near a bend line.
pub(crate) const HOLES: &str = "lo_gan_be";

/// Another table of a section, beside its records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Sheet {
    Data(String),
    /// The own standards of every company.
    Standards,
    Plates,
    /// Which order was made after which.
    Links,
    /// The holes near a bend line, measured in the drawings.
    Holes,
    /// Rows without evidence.
    Missing,
    History,
}

/// What is chosen inside a section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Spot {
    Main,
    Branch(String),
    Twig(String, String),
    Sheet(Sheet),
    /// The page of the four levels.
    Four(Focus),
    /// The diagrams of what is joined to what.
    Map,
}

/// What the page of the four levels is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Focus {
    All,
    /// All of them, this table lit up.
    Table(String),
    /// The entry with this ID, through the levels.
    Entry(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub sec: Sec,
    pub spot: Spot,
    /// The records as a table.
    pub as_table: bool,
}

impl Place {
    pub fn new(sec: Sec, spot: Spot) -> Place {
        Place {
            sec,
            spot,
            as_table: false,
        }
    }

    /// The table to show; `None` shows the records of the section.
    pub fn sheet(&self, facts: &Facts) -> Option<Sheet> {
        match &self.spot {
            Spot::Sheet(s) => Some(s.clone()),
            Spot::Four(_) | Spot::Map => None,
            _ if facts.has_records(self.sec) => None,
            _ => sheets(self.sec, facts).into_iter().next(),
        }
    }

    /// What a tab opens with.
    pub fn first(part: Part) -> Place {
        let spot = match part {
            Part::Levels => Spot::Four(Focus::All),
            _ => Spot::Main,
        };
        Place::new(part.secs()[0], spot)
    }

    /// The table of the store this place shows.
    pub fn table(&self, facts: &Facts) -> Option<String> {
        match (self.sheet(facts), &self.spot) {
            (_, Spot::Four(_) | Spot::Map) => None,
            (Some(s), _) => s.stored_as().map(str::to_owned),
            (None, _) => Some(facts.stored_as(self.sec).to_owned()).filter(|s| !s.is_empty()),
        }
    }
}

impl Sheet {
    /// Its table in the store.
    pub fn stored_as(&self) -> Option<&str> {
        Some(match self {
            Sheet::Data(b) => b,
            Sheet::Standards => "quy_chuan",
            Sheet::Plates => "tam",
            Sheet::Links => "quan_he",
            Sheet::Holes => HOLES,
            Sheet::History => "lich_su_tu_vung",
            Sheet::Missing => return None,
        })
    }
}

/// A table of the store and where it stands in the four levels.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Stored {
    pub table: String,
    /// 1 to 4.
    pub level: u8,
    /// What its IDs start with: `T-VL`.
    pub code: String,
    pub rows: Option<u64>,
    /// Rows that wait for evidence.
    pub missing: u64,
}

/// What the store said about its tables, read from the answers of the tree's own queries.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Facts {
    pub tables: Vec<Table>,
    pub levels: Vec<Stored>,
    rows: BTreeMap<String, Vec<Row>>,
    /// Rows that wait for evidence; `None` when the store does not count them.
    pub missing: Option<u64>,
    /// An AI is told not to use a row without evidence.
    pub strict: bool,
    pub orders: Option<u64>,
    /// The skills of this machine; `None` until they were read. The store has nothing of them.
    pub skills: Option<Skills>,
}

/// Rows one query of the store gives at most.
const MOST: u64 = 1000;

/// Every row of a table, as many queries as it takes.
pub(crate) fn whole_table(table: &str, rows: u64) -> Vec<Value> {
    (0..rows.div_ceil(MOST))
        .map(|p| {
            let a = json!({ "hanh_dong": "xem", "bang": table, "gioi_han": MOST, "tu": p * MOST });
            query(&format!("rows:{table}:{p}"), DATA, a)
        })
        .collect()
}

impl Facts {
    pub fn read(data: &Map<String, Value>) -> Facts {
        let mut rows: BTreeMap<String, Vec<Row>> = BTreeMap::new();
        let mut pages: Vec<(&str, u64, &Value)> = (data.iter())
            .filter_map(|(k, v)| {
                let (table, page) = k.strip_prefix("rows:")?.rsplit_once(':')?;
                Some((table, page.parse().ok()?, v))
            })
            .collect();
        let tables = answer::<Tables>(data, "ds").map_or(vec![], |a| a.bang);
        // The last page of a table that got shorter is still among the answers.
        pages.retain(|(table, page, _)| {
            let b = tables.iter().find(|b| b.ten == *table);
            b.is_none_or(|b| page * MOST < b.so_dong)
        });
        pages.sort_by_key(|p| p.1);
        for (table, _, v) in pages {
            let all = v["dong"].as_array().into_iter().flatten();
            (rows.entry(table.to_owned()).or_default())
                .extend(all.filter_map(|r| r.as_object().cloned()));
        }
        let missing: BTreeMap<&str, u64> = (data.get("dem").and_then(|v| v["bang"].as_array()))
            .into_iter()
            .flatten()
            .filter_map(|b| Some((b["ten"].as_str()?, b["thieu"].as_u64()?)))
            .collect();
        let levels = (data.get("bon-cap").and_then(|v| v["cap"].as_array()))
            .into_iter()
            .flatten()
            .flat_map(|c| {
                let level = c["cap"].as_u64().and_then(|n| u8::try_from(n).ok());
                let tables = c["bang"].as_array().into_iter().flatten();
                tables.map(move |b| (level, b))
            })
            .filter_map(|(level, b)| {
                let table = b["ten"].as_str()?;
                Some(Stored {
                    table: table.to_owned(),
                    level: level?,
                    code: text(&b["ma"]),
                    rows: b["so_dong"].as_u64(),
                    missing: missing.get(table).copied().unwrap_or(0),
                })
            })
            .collect();
        Facts {
            tables,
            levels,
            rows,
            missing: data.get("cho").and_then(|v| v["tong"].as_u64()),
            strict: data
                .get("dem")
                .is_some_and(|v| v["ai_can_bang_chung"] == true),
            orders: data.get("don").and_then(|v| v["tong"].as_u64()),
            skills: None,
        }
    }

    /// The store knows the four levels and keeps evidence. An older plugin gives up on a whole run
    /// that asks for them.
    pub fn four_levels(&self) -> bool {
        self.table("luat").is_some()
    }

    /// What the tree needs for this section. The first answer says what else can be asked.
    pub fn queries(&self, sec: Sec) -> Vec<Value> {
        let mut all = vec![query("ds", DATA, json!({ "hanh_dong": "ds" }))];
        if self.tables.is_empty() {
            return all;
        }
        let one = json!({ "hanh_dong": "ds", "gioi_han": 1, "tu": 0 });
        all.push(query("don", ORDERS, one));
        if self.four_levels() {
            all.push(query("bon-cap", "bon-cap", json!({})));
            all.push(query("dem", "bang-chung", json!({ "hanh_dong": "dem" })));
            let one = json!({ "hanh_dong": "cho", "tim": "", "gioi_han": 1, "tu": 0 });
            all.push(query("cho", "bang-chung", one));
        }
        // The errors and their groups come ready made, see `plugin_kho_loi`.
        let own = (self.records(sec)).filter(|_| !matches!(sec, Sec::Faults | Sec::Common));
        for name in ["ten_phu"].into_iter().chain(own) {
            if let Some(b) = self.table(name) {
                all.extend(whole_table(name, b.so_dong));
            }
        }
        all
    }

    pub fn table(&self, name: &str) -> Option<&Table> {
        self.tables.iter().find(|b| b.ten == name)
    }

    /// The data table whose rows are the records of a section. An older store lacks some of them.
    pub fn records(&self, sec: Sec) -> Option<&'static str> {
        let newer = match sec {
            Sec::Prices => PRICE_KINDS,
            Sec::Common => FAULT_GROUPS,
            Sec::Checklist => CHECKLIST,
            Sec::Checks => CHECKED_RULES,
            _ => return sec.table(),
        };
        self.table(newer).map(|_| newer)
    }

    /// The store keeps the 8D sheets (G26).
    pub fn has_sheets(&self) -> bool {
        self.table(SHEET_LINES).is_some()
    }

    pub fn has_records(&self, sec: Sec) -> bool {
        sec.has_records() || sec == Sec::Skills || self.records(sec).is_some()
    }

    /// The table of the store that gives the level of a section.
    pub fn stored_as(&self, sec: Sec) -> &'static str {
        match sec {
            // A word that waits is a spelling of a material.
            Sec::Materials | Sec::Waiting => "vat_lieu",
            Sec::Firms => "khach",
            Sec::Orders => "don",
            _ => self.records(sec).unwrap_or_default(),
        }
    }

    pub fn rows(&self, table: &str) -> &[Row] {
        self.rows.get(table).map_or(&[], Vec::as_slice)
    }

    pub fn level(&self, table: &str) -> Option<u8> {
        (self.levels.iter())
            .find(|l| l.table == table)
            .map(|l| l.level)
    }

    /// The table a row with this ID stands in. `L-QC-0001` starts like a rule too: the longest wins.
    pub fn table_of(&self, ma: &str) -> Option<&str> {
        (self.levels.iter())
            .filter(|l| !l.code.is_empty())
            .filter(|l| {
                ma.strip_prefix(&*l.code)
                    .is_some_and(|s| s.starts_with('-'))
            })
            .max_by_key(|l| l.code.len())
            .map(|l| l.table.as_str())
    }

    /// The level of a sheet, for its dot.
    pub fn sheet_level(&self, sheet: &Sheet) -> Option<u8> {
        self.level(sheet.stored_as()?)
    }

    /// Where the ID of a branch stands in the table of side names.
    fn name_tip(&self, kind: &str, name: &str) -> Option<String> {
        Some(format!("{}: {}", level_words(1), self.name_id(kind, name)?))
    }

    pub fn name_id(&self, kind: &str, name: &str) -> Option<String> {
        let row = self.rows("ten_phu").iter().find(|r| {
            r.get("loai").is_some_and(|v| v == kind) && r.get("ten").is_some_and(|v| v == name)
        })?;
        Some(text(row.get("ma_id")?))
    }
}

/// `Cấp 1, Tên gọi`.
pub(crate) fn level_words(level: u8) -> String {
    let name = match level {
        1 => "kho.level_names",
        2 => "kho.level_links",
        3 => "kho.level_facts",
        _ => "kho.level_rules",
    };
    format!("{} {level}, {}", t("kho.c_level"), t(name))
}

/// The level of an ID: its first letter.
pub(crate) fn level_of(ma: &str) -> Option<u8> {
    let i = "TQDL".find(ma.chars().next()?)?;
    u8::try_from(i + 1).ok()
}

/// The coloured point of a level.
pub(crate) fn dot(level: Option<u8>) -> Element {
    let Some(n) = level else { return rsx! {} };
    rsx! { span { class: format!("kt-o kt-c{n}"), role: "img", title: level_words(n), "aria-label": level_words(n) } }
}

/// The section a data table stands in; `None` when its rows are the records of one.
pub(crate) fn home(table: &Table) -> Option<Sec> {
    Some(match (table.ten.as_str(), table.muc.as_str()) {
        ("khuon" | "cong_doan" | "thuat_ngu" | PRICE_KINDS, _) => return None,
        (FAULTS | FAULT_GROUPS | CHECKLIST | CHECKED_RULES, _) => return None,
        (SHEET_LINES, _) => Sec::Faults,
        (PLATE_PRICES, _) => Sec::Prices,
        // Only the search across the store opens the other views.
        (_, SEEN) => return None,
        ("ten_phu", _) => Sec::Terms,
        ("lo_gan_be", _) => Sec::Orders,
        (_, "gia") => Sec::Prices,
        (_, "dinh_nghia") => Sec::Levels,
        (_, "vat_lieu") => Sec::Materials,
        (_, "tri_thuc") => Sec::Cases,
        (name, _) if name.starts_with("be_") => Sec::Bends,
        _ => Sec::Works,
    })
}

/// The other tables of a section, in the order of the tree.
pub(crate) fn sheets(sec: Sec, facts: &Facts) -> Vec<Sheet> {
    let mut data: Vec<&Table> = (facts.tables.iter())
        .filter(|b| home(b) == Some(sec) && b.ten != HOLES)
        .collect();
    data.sort_by_key(|b| b.ten != "dn_quan_he");
    let mut all: Vec<Sheet> = data
        .into_iter()
        .map(|b| Sheet::Data(b.ten.clone()))
        .collect();
    match sec {
        Sec::Firms => all.push(Sheet::Standards),
        Sec::Orders => {
            all.insert(0, Sheet::Plates);
            all.push(Sheet::Links);
            // A store that does not measure them has nothing to show.
            all.extend(facts.level(HOLES).map(|_| Sheet::Holes));
        }
        Sec::Waiting if facts.missing.is_some() => all.push(Sheet::Missing),
        Sec::Levels => all.push(Sheet::History),
        _ => {}
    }
    all
}

pub(crate) fn sheet_title(sheet: &Sheet, facts: &Facts) -> String {
    let words = match sheet {
        Sheet::Data(b) => {
            return facts.table(b).map_or_else(|| b.clone(), |b| b.nhan.clone());
        }
        Sheet::Standards => "kho.standards",
        Sheet::Plates => "kho.plates",
        Sheet::Links => "kho.relations",
        Sheet::Holes => "kho.box_holes",
        Sheet::Missing => "kho.missing",
        Sheet::History => "kho.history",
    };
    t(words).to_owned()
}

fn sheet_count(sheet: &Sheet, kho: &Kho, facts: &Facts) -> Option<u64> {
    match sheet {
        // One line for each plate: the store itself counts only those that say something.
        Sheet::Data(b) if b == PLATE_PRICES => facts.levels.iter().find(|b| b.table == "tam")?.rows,
        Sheet::Data(b) => facts.table(b).map(|b| b.so_dong),
        Sheet::Standards => {
            let firms = kho.cong_ty.iter().map(|c| c.quy_chuan.len());
            let groups = kho.nhom_ct.iter().map(|g| g.quy_chuan.len());
            Some(firms.chain(groups).sum::<usize>() as u64)
        }
        Sheet::Links => Some(kho.quan_he.len() as u64),
        Sheet::Missing => facts.missing,
        Sheet::Holes => facts.levels.iter().find(|b| b.table == HOLES)?.rows,
        Sheet::Plates | Sheet::History => None,
    }
}

/// Relations a person still has to agree to.
fn sheet_tip(sheet: &Sheet, kho: &Kho) -> Option<String> {
    let (n, _) = Tab::Relations
        .count(kho)
        .filter(|n| *sheet == Sheet::Links && n.0 > 0)?;
    Some(format!("{n} {}", t("kho.wait_for_you")))
}

/// How many records a section has.
pub(crate) fn total(sec: Sec, kho: &Kho, facts: &Facts) -> Option<u64> {
    let list = |tab: Tab| tab.count(kho).map(|n| n.0 as u64);
    match sec {
        Sec::Materials => list(Tab::Materials),
        // A group is an entry too, not a company.
        Sec::Firms => list(Tab::Companies).map(|n| n + kho.nhom_ct.len() as u64),
        Sec::Waiting => list(Tab::Words),
        Sec::Orders => facts.orders,
        Sec::Skills => (facts.skills.as_ref()).map(|s| (s.all.len() + s.tools.len()) as u64),
        // Those an AI reported count once a person took them.
        Sec::Faults => (facts.table(FAULTS)).map(|b| b.so_dong.saturating_sub(b.so_can_xac_nhan)),
        _ => facts.table(facts.records(sec)?).map(|b| b.so_dong),
    }
}

/// One line of the list beside the tree.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Item {
    pub id: String,
    pub name: String,
    pub note: String,
    /// Stands under the one above it.
    pub inner: bool,
    /// The branch, and the branch of it; empty when the store has nothing there.
    pub branch: String,
    pub twig: Option<String>,
    /// An order an error was once reported on.
    pub had_faults: bool,
}

impl Item {
    pub fn is_in(&self, spot: &Spot) -> bool {
        match spot {
            Spot::Branch(b) => *b == self.branch,
            Spot::Twig(b, g) => *b == self.branch && Some(g) == self.twig.as_ref(),
            Spot::Main | Spot::Sheet(_) | Spot::Four(_) | Spot::Map => true,
        }
    }
}

/// `3 tấm`, nothing for none.
fn some_of(n: i64, unit: &str) -> String {
    match n {
        0 => String::new(),
        n => format!("{n} {unit}"),
    }
}

/// The records of a section that hold `find`. The orders are asked for a page at a time instead.
pub(crate) fn items(sec: Sec, kho: &Kho, facts: &Facts, find: &str) -> Vec<Item> {
    if let Some(table) = facts.records(sec) {
        let find = fold(find);
        let of = |r: &Row, k: &str| r.get(k).map(text).unwrap_or_default();
        return (facts.rows(table).iter())
            .filter(|r| find.is_empty() || r.values().any(|v| fold(&text(v)).contains(&find)))
            .map(|r| Item {
                id: of(r, "id"),
                name: Some(of(r, "ten"))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| t("kho.blank").into()),
                note: match (sec, of(r, "do_day")) {
                    (Sec::Dies, d) if !d.is_empty() => format!("{d} mm"),
                    (Sec::Prices, _) => of(r, "nhom"),
                    _ => String::new(),
                },
                branch: of(r, sec.branch_column()),
                ..Item::default()
            })
            .collect();
    }
    if sec == Sec::Skills {
        return (facts.skills.as_ref()).map_or(vec![], |s| s.items(find));
    }
    let ids = |tab| found(kho, tab, find).into_iter();
    match sec {
        Sec::Waiting => ids(Tab::Words)
            .filter_map(|id| kho.tu_la.iter().find(|w| w.cach_viet == id))
            .map(|w| Item {
                id: w.cach_viet.clone(),
                name: w.cach_viet.clone(),
                note: some_of(w.so_tam, t("kho.plate_count")),
                ..Item::default()
            })
            .collect(),
        Sec::Materials => ids(Tab::Materials)
            .filter_map(|id| kho.vat_lieu.iter().find(|m| m.ten == id))
            .map(|m| Item {
                id: m.ten.clone(),
                name: m.ten.clone(),
                note: some_of(m.so_tam, t("kho.plate_count")),
                inner: false,
                branch: m.ho.clone().unwrap_or_default(),
                twig: Some(m.mac.clone().unwrap_or_default()),
                had_faults: false,
            })
            .collect(),
        Sec::Firms => ids(Tab::Companies)
            .filter_map(|id| {
                if let Some(g) = kho.group(&id) {
                    return Some(Item {
                        id,
                        name: g.ten.clone(),
                        note: some_of(g.so_don, t("kho.orders")),
                        branch: t("kho.firm").into(),
                        ..Item::default()
                    });
                }
                let c = kho.company(&id)?;
                let second = c.cap_1.is_some();
                Some(Item {
                    id,
                    name: full_name(c),
                    note: some_of(c.so_don, t("kho.orders")),
                    inner: second,
                    branch: t(if second { "kho.level_2" } else { "kho.level_1" }).into(),
                    ..Item::default()
                })
            })
            .collect(),
        _ => vec![],
    }
}

/// A branch of the tree and how many records are in it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Branch {
    pub spot: Spot,
    pub name: String,
    pub count: u64,
    /// Its ID in the table of side names.
    pub tip: Option<String>,
    pub twigs: Vec<Branch>,
}

/// The branches the records of a section fall into, in the order they come; those without one last.
pub(crate) fn branches(sec: Sec, items: &[Item], facts: &Facts) -> Vec<Branch> {
    let mut all: Vec<Branch> = vec![];
    let put = |all: &mut Vec<Branch>, spot: Spot, name: &str, kind: &str, none: &'static str| {
        if let Some(i) = all.iter().position(|b| b.spot == spot) {
            all[i].count += 1;
            return i;
        }
        let words = match (name, sec) {
            ("", _) => t(none).to_owned(),
            (n, Sec::Dies) => format!("{} {n}", t("kho.dies")),
            (n, _) => n.to_owned(),
        };
        all.push(Branch {
            spot,
            name: words,
            count: 1,
            tip: facts.name_tip(kind, name),
            twigs: vec![],
        });
        all.len() - 1
    };
    // A list that knows no groups has no branches.
    if items.iter().all(|i| i.branch.is_empty()) {
        return all;
    }
    let [kind, twig_kind] = sec.name_kinds();
    for i in items {
        let b = &i.branch;
        let at = put(
            &mut all,
            Spot::Branch(b.clone()),
            b,
            kind,
            "kho.branch_blank",
        );
        if let Some(g) = &i.twig {
            let spot = Spot::Twig(b.clone(), g.clone());
            put(&mut all[at].twigs, spot, g, twig_kind, "kho.twig_blank");
        }
    }
    all.sort_by_key(|b| b.spot == Spot::Branch(String::new()));
    all
}

/// `Gồm` and `Không gồm` of a table of names.
pub(crate) fn scope(place: &Place, facts: &Facts) -> Option<[&'static str; 2]> {
    let table = match (place.sheet(facts), &place.spot) {
        (Some(Sheet::Data(b)), _) => b,
        (Some(_), _) => return None,
        (None, _) if place.sec == Sec::Waiting => return None,
        (None, Spot::Branch(b)) if place.sec == Sec::Terms && b == ORDER_WORDS => b.clone(),
        (None, _) => facts.stored_as(place.sec).to_owned(),
    };
    let [a, b] = match table.as_str() {
        "vat_lieu" => ["kho.in_materials", "kho.out_materials"],
        "be_mat" => ["kho.in_surfaces", "kho.out_surfaces"],
        "cong_doan" => ["kho.in_steps", "kho.out_steps"],
        "khach" => ["kho.in_companies", "kho.out_companies"],
        ORDER_WORDS => ["kho.in_order_words", "kho.out_order_words"],
        PRICE_KINDS => ["kho.in_price_kinds", "kho.out_price_kinds"],
        _ => return None,
    };
    Some([t(a), t(b)])
}

/// The branch of the terms that holds the names of the order parts.
const ORDER_WORDS: &str = "Đơn hàng";

/// `3.493`, as the rest of the office writes it.
pub(crate) fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// The tree on the left; for the overview, one row of buttons.
#[component]
pub(crate) fn Nav(place: Place, kho: Option<Kho>, facts: Facts, on_go: Callback<Place>) -> Element {
    let part = place.sec.part();
    let kho = kho.unwrap_or_default();
    let now = place.sheet(&facts);
    if part == Part::Faults {
        return rsx! {
            div { class: "kd-phan shrink-0", role: "group", "aria-label": t("kho.sections"),
                for sec in part.secs().iter().copied() {
                    button {
                        key: "{sec:?}",
                        r#type: "button",
                        "data-role": "kho-muc-{sec:?}",
                        "aria-pressed": (place.sec == sec).to_string(),
                        onclick: move |_| on_go.call(Place::new(sec, Spot::Main)),
                        {sec.title()}
                        if let Some(n) = total(sec, &kho, &facts) {
                            span { class: "kt-so", " {thousands(n)}" }
                        }
                    }
                }
            }
        };
    }
    if part == Part::Levels {
        let pages = [("kho.four", Spot::Four(Focus::All)), ("kho.map", Spot::Map)];
        let here = |spot: &Spot| match spot {
            Spot::Four(_) => matches!(place.spot, Spot::Four(_)),
            spot => place.spot == *spot,
        };
        return rsx! {
            div { class: "flex shrink-0 flex-wrap gap-1.5", role: "group", "aria-label": t("kho.tables"),
                for (words, spot) in pages.into_iter().filter(|_| facts.four_levels()) {
                    button {
                        key: "{words}",
                        class: format!("{SMALL} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                        r#type: "button",
                        "aria-pressed": here(&spot).to_string(),
                        onclick: {
                            let to = Place::new(Sec::Levels, spot);
                            move |_| on_go.call(to.clone())
                        },
                        {t(words)}
                    }
                }
                for s in sheets(Sec::Levels, &facts) {
                    button {
                        key: "{s:?}",
                        class: format!("{SMALL} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                        r#type: "button",
                        "aria-pressed": (now.as_ref() == Some(&s)).to_string(),
                        onclick: {
                            let to = Place::new(Sec::Levels, Spot::Sheet(s.clone()));
                            move |_| on_go.call(to.clone())
                        },
                        {sheet_title(&s, &facts)}
                        if let Some(n) = sheet_count(&s, &kho, &facts) {
                            " ({thousands(n)})"
                        }
                    }
                }
            }
        };
    }
    rsx! {
        nav { class: "kt-nav", "aria-label": t("kho.sections"),
            for sec in part.secs().iter().copied() {
                Section { key: "{sec:?}", sec, place: place.clone(), kho: kho.clone(), facts: facts.clone(), on_go }
            }
        }
    }
}

#[component]
fn Section(sec: Sec, place: Place, kho: Kho, facts: Facts, on_go: Callback<Place>) -> Element {
    let open = place.sec == sec;
    let now = place.sheet(&facts).filter(|_| open);
    let tables = sheets(sec, &facts);
    let to = move |spot: Spot| on_go.call(Place::new(sec, spot));
    let own = open && now.is_none();
    // Every branch is a name. The levels come with a later answer than the tables.
    // The skills are none of the four levels.
    let names = (!facts.levels.is_empty() && sec != Sec::Skills).then_some(1);
    let level = match (facts.stored_as(sec), tables.first()) {
        ("", Some(s)) if !facts.has_records(sec) => facts.sheet_level(s),
        (name, _) => facts.level(name),
    };
    let all = if open {
        branches(sec, &items(sec, &kho, &facts, ""), &facts)
    } else {
        vec![]
    };
    // A section of one table is that table.
    let tables = if open && (facts.has_records(sec) || tables.len() > 1) {
        tables
    } else {
        vec![]
    };
    // The twig is current, its branch only shows that it is open.
    let holds = |b: &Branch| {
        matches!((&place.spot, &b.spot), (Spot::Twig(a, _) | Spot::Branch(a), Spot::Branch(b)) if a == b)
            && own
    };
    rsx! {
        button {
            class: if open { "kt-dong kt-mocon" } else { "kt-dong" },
            r#type: "button",
            "aria-current": (own && place.spot == Spot::Main).to_string(),
            onclick: move |_| to(Spot::Main),
            span { {dot(level)} {sec.title()} }
            if let Some(n) = total(sec, &kho, &facts) {
                if sec == Sec::Waiting {
                    if n > 0 {
                        span { class: "kt-viec", {thousands(n)} }
                    }
                } else {
                    span { class: "kt-so", {thousands(n)} }
                }
            }
        }
        if !all.is_empty() || !tables.is_empty() {
            div { class: "kt-cay",
                for b in all {
                    div { key: "{b.spot:?}", class: "kt-nhanh",
                        Leaf { branch: b.clone(), level: names, current: own && place.spot == b.spot, open: holds(&b), on_go: to }
                        if holds(&b) && !b.twigs.is_empty() {
                            div { class: "kt-cay",
                                for g in b.twigs {
                                    div { key: "{g.spot:?}", class: "kt-nhanh",
                                        Leaf { branch: g.clone(), level: names, current: own && place.spot == g.spot, on_go: to }
                                    }
                                }
                            }
                        }
                    }
                }
                for s in tables {
                    div { key: "{s:?}", class: "kt-nhanh",
                        button {
                            class: "kt-dong kt-con",
                            r#type: "button",
                            "aria-current": (now.as_ref() == Some(&s)).to_string(),
                            title: sheet_tip(&s, &kho),
                            onclick: {
                                let s = s.clone();
                                move |_| to(Spot::Sheet(s.clone()))
                            },
                            span { {dot(facts.sheet_level(&s))} {sheet_title(&s, &facts)} }
                            if let Some(n) = sheet_count(&s, &kho, &facts) {
                                span { class: "kt-so", {thousands(n)} }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The button of a branch.
#[component]
fn Leaf(
    branch: Branch,
    level: Option<u8>,
    current: bool,
    #[props(default)] open: bool,
    on_go: Callback<Spot>,
) -> Element {
    let spot = branch.spot;
    rsx! {
        button {
            class: if open { "kt-dong kt-con kt-mocon" } else { "kt-dong kt-con" },
            r#type: "button",
            title: branch.tip,
            "aria-current": current.to_string(),
            onclick: move |_| on_go.call(spot.clone()),
            span { {dot(level)} {branch.name} }
            span { class: "kt-so", {thousands(branch.count)} }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use std::collections::BTreeSet;

    fn table(ten: &str, nhan: &str, muc: &str, rows: usize, cot: Value) -> Value {
        json!({ "ten": ten, "nhan": nhan, "muc": muc, "so_dong": rows, "cot": cot })
    }

    /// Invented answers of the tree's own queries, from a store with four levels.
    pub(crate) fn data() -> Map<String, Value> {
        let col = |ten: &str, nhan: &str| json!({ "ten": ten, "nhan": nhan, "kieu": "chu" });
        let names = json!([
            col("nhom", "Nhóm"),
            col("ten", "Tên"),
            col("nghia", "Nghĩa")
        ]);
        let die = json!([
            col("ten", "Khuôn"),
            col("kieu", "Kiểu"),
            col("do_day", "Tấm dày")
        ]);
        let mut all = vec![
            table("khuon", "Khuôn nhấn", "gia_cong", 4, die),
            table("cong_doan", "Công đoạn", "gia_cong", 3, names.clone()),
            table("thuat_ngu", "Thuật ngữ", "tri_thuc", 1002, names),
        ];
        for (ten, nhan, muc) in [
            ("truong_hop", "Trường hợp đã gặp", "tri_thuc"),
            ("loi_don", "Lỗi đã gặp", "tri_thuc"),
            ("be_mat", "Bề mặt", "vat_lieu"),
            ("kho_vat_lieu", "Khổ tấm", "vat_lieu"),
            ("ten_phu", "Tên phụ", "vat_lieu"),
            ("be_90", "Bẻ 90°", "gia_cong"),
            ("be_day", "Độ dày trên Fname", "gia_cong"),
            ("be_nhon", "Bẻ góc nhọn: denta", "gia_cong"),
            ("be_nhon_r", "Bẻ góc nhọn: R", "gia_cong"),
            ("be_thu", "Góc bẻ thử", "gia_cong"),
            ("gioi_han", "Giới hạn gia công", "gia_cong"),
            ("gia_vat_lieu", "Giá vật liệu", "gia"),
            ("gia_cai_dat", "Cài đặt giá", "gia"),
            ("dn_loai", "Loại và thuộc tính", "dinh_nghia"),
            ("dn_quan_he", "Quan hệ", "dinh_nghia"),
            ("dn_property", "Property của quan hệ", "dinh_nghia"),
            ("luat", "Luật", "dinh_nghia"),
        ] {
            all.push(table(ten, nhan, muc, 7, json!([col("ten", "Tên")])));
        }
        let mut words: Vec<Value> = (0..1000)
            .map(|i| json!({ "id": i, "nhom": "Đơn hàng", "ten": format!("từ {i}") }))
            .collect();
        words[7]["nhom"] = "Bẻ".into();
        let rows = |all: Value| json!({ "dong": all });
        let v = json!({
            "ds": { "bang": all },
            "don": { "tong": 12 },
            "dem": { "ai_can_bang_chung": true },
            "cho": { "tong": 5 },
            "bon-cap": { "cap": [
                { "cap": 1, "bang": [{ "ten": "vat_lieu" }, { "ten": "khach" }, { "ten": "cong_doan" }, { "ten": "thuat_ngu" }] },
                { "cap": 3, "bang": [{ "ten": "khuon" }, { "ten": "be_90" }, { "ten": "don" }] },
                { "cap": 4, "bang": [{ "ten": "luat" }, { "ten": "quy_chuan" }] }] },
            "rows:khuon:0": rows(json!([
                { "id": 1, "ma_id": "D-KN-0001", "ten": "V8", "kieu": "V", "do_day": "1" },
                { "id": 2, "ma_id": "D-KN-0002", "ten": "V12", "kieu": "V", "do_day": "1.5 2" },
                { "id": 3, "ten": "U40", "kieu": "U" }, { "id": 4, "ten": "X", "kieu": null }])),
            "rows:cong_doan:0": rows(json!([
                { "id": 1, "ten": "Bẻ", "nhom": "Bẻ" }, { "id": 2, "ten": "Khoan", "nhom": "Lỗ" },
                { "id": 3, "ten": "Taro", "nhom": "Lỗ" }])),
            "rows:thuat_ngu:1": rows(json!([
                { "id": 1000, "nhom": "Bẻ", "ten": "曲げ" }, { "id": 1001, "nhom": "", "ten": "?" }])),
            "rows:thuat_ngu:0": rows(words.into()),
            "rows:ten_phu:0": rows(json!([
                { "ma_id": "T-TP-0003", "loai": "Nhóm vật liệu", "ten": "Inox" },
                { "ma_id": "T-TP-0004", "loai": "Kiểu khuôn", "ten": "V" }])),
        });
        v.as_object().unwrap().clone()
    }

    pub(crate) fn kho() -> Kho {
        let rule =
            json!({ "id": 1, "nhom": "uon", "noi_dung": "V lớn hơn", "can_cu": "đơn 900112" });
        serde_json::from_value(json!({
            "ban": 12,
            "tu_la": [{ "cach_viet": "SUS304 No1", "so_tam": 41 }],
            "vat_lieu": [
                { "ma_id": "T-VL-0001", "ten": "SUS304 2B", "mac": "SUS304", "ho": "Inox", "loai": "SUS", "so_tam": 9 },
                { "ten": "SUS304 No.1", "mac": "SUS304", "ho": "Inox" },
                { "ten": "SUS430 BA", "mac": "SUS430", "ho": "Inox" },
                { "ten": "SPHC", "mac": "SPHC", "ho": "Thép" },
                { "ten": "Đồng lá" }],
            "nhom_ct": [{ "id": 3, "ten": "Hãng N", "thanh_vien": ["Nhánh 1"], "so_don": 2, "quy_chuan": [rule] }],
            "cong_ty": [
                { "ten": "Nhánh 1", "id_nhom": 3, "so_don": 2 },
                { "ten": "Khách A", "so_don": 3, "quy_chuan": [rule] },
                { "ten": "Cuối", "cap_1": "Khách A", "so_don": 1 }],
            "quan_he": [{ "id_don": 7, "ma": "900208", "ma_goc": "900112", "loai": "lap_lai", "trang_thai": "may_doc", "tinh_trang_goc": "co" }]
        }))
        .unwrap()
    }

    /// KN 40: the branches add up to the section, the twigs to their branch, and the list of each
    /// holds as many lines as the tree says.
    #[test]
    fn kn_40_the_counts_of_the_tree_are_the_lines_of_the_list() {
        let (kho, facts) = (kho(), Facts::read(&data()));
        for (sec, some) in [
            (
                Sec::Materials,
                vec![("Inox", 3), ("Thép", 1), ("Chưa có nhóm", 1)],
            ),
            (
                Sec::Dies,
                vec![("Khuôn V", 2), ("Khuôn U", 1), ("Chưa có nhóm", 1)],
            ),
            (Sec::Works, vec![("Bẻ", 1), ("Lỗ", 2)]),
            (
                Sec::Terms,
                vec![("Đơn hàng", 999), ("Bẻ", 2), ("Chưa có nhóm", 1)],
            ),
            (Sec::Firms, vec![("Nhóm", 1), ("Cấp 1", 2), ("Cấp 2", 1)]),
        ] {
            let all = items(sec, &kho, &facts, "");
            let tree = branches(sec, &all, &facts);
            let got: Vec<_> = tree.iter().map(|b| (b.name.as_str(), b.count)).collect();
            assert_eq!(got, some, "{sec:?}");
            let sum: u64 = tree.iter().map(|b| b.count).sum();
            assert_eq!(Some(sum), total(sec, &kho, &facts), "{sec:?}");
            for b in &tree {
                let twigs: u64 = b.twigs.iter().map(|g| g.count).sum();
                assert!(b.twigs.is_empty() || twigs == b.count, "{b:?}");
                for one in [b].into_iter().chain(&b.twigs) {
                    let lines = all.iter().filter(|i| i.is_in(&one.spot)).count();
                    assert_eq!(lines as u64, one.count, "{one:?}");
                }
            }
        }
        let tree = branches(
            Sec::Materials,
            &items(Sec::Materials, &kho, &facts, ""),
            &facts,
        );
        assert_eq!(tree[0].tip.as_deref(), Some("Cấp 1, Tên gọi: T-TP-0003"));
        let words = items(Sec::Waiting, &kho, &facts, "");
        assert_eq!(words.len(), 1);
        assert!(branches(Sec::Waiting, &words, &facts).is_empty());
        let grades: Vec<_> = tree[0]
            .twigs
            .iter()
            .map(|g| (g.name.as_str(), g.count))
            .collect();
        assert_eq!(grades, [("SUS304", 2), ("SUS430", 1)]);
    }

    fn nav(place: Place) -> String {
        #[component]
        fn Draw(place: Place) -> Element {
            let on_go = use_callback(|_: Place| {});
            rsx! { Nav { place, kho: kho(), facts: Facts::read(&data()), on_go } }
        }
        let mut dom = VirtualDom::new_with_props(Draw, DrawProps { place });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// KN 1: all six tabs and every section open, every table of the store and every list of the old
    /// tabs is at one place, with the number of rows the store gives.
    #[test]
    fn kn_1_every_table_has_one_place_and_the_count_of_the_store() {
        let (kho, facts) = (kho(), Facts::read(&data()));
        let secs: Vec<Sec> = TABS.iter().flat_map(|p| p.secs()).copied().collect();
        let mut seen: Vec<String> = vec![];
        for sec in secs {
            let h = nav(Place::new(sec, Spot::Main));
            assert_controls_named(&h);
            if sec.part() != Part::Levels {
                assert!(h.contains(sec.title()), "{sec:?} {h}");
            }
            seen.extend(sec.table().map(str::to_owned));
            for s in sheets(sec, &facts) {
                assert!(h.contains(&sheet_title(&s, &facts)), "{s:?} {h}");
                match &s {
                    Sheet::Data(b) => {
                        let rows = facts.table(b).unwrap().so_dong;
                        assert_eq!(sheet_count(&s, &kho, &facts), Some(rows));
                        seen.push(b.clone());
                    }
                    other => seen.push(format!("{other:?}")),
                }
                let there = nav(Place::new(sec, Spot::Sheet(s)));
                let on = [
                    there.matches("aria-current=\"true\"").count(),
                    there.matches("aria-pressed=\"true\"").count(),
                ];
                assert_eq!(on.iter().sum::<usize>(), 1, "{there}");
            }
        }
        let mut want: BTreeSet<String> = facts.tables.iter().map(|b| b.ten.clone()).collect();
        want.extend(["Standards", "Plates", "Links", "Missing", "History"].map(str::to_owned));
        assert_eq!(seen.len(), want.len(), "{seen:?}");
        assert_eq!(seen.into_iter().collect::<BTreeSet<_>>(), want);
        assert_eq!(total(Sec::Terms, &kho, &facts), Some(1002));
        assert_eq!(total(Sec::Orders, &kho, &facts), Some(12));
        assert_eq!(sheet_count(&Sheet::Standards, &kho, &facts), Some(2));
        assert_eq!(sheet_count(&Sheet::Missing, &kho, &facts), Some(5));
    }

    #[test]
    fn an_older_store_is_asked_only_what_it_knows() {
        let ask = |f: &Facts, sec| -> Vec<String> {
            (f.queries(sec).iter())
                .map(|q| q["khoa"].as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(ask(&Facts::default(), Sec::Dies), ["ds"]);
        let mut old = Facts::read(&data());
        old.tables
            .retain(|b| b.muc != "dinh_nghia" && b.ten != "ten_phu");
        assert_eq!(ask(&old, Sec::Dies), ["ds", "don", "rows:khuon:0"]);
        let new = ask(&Facts::read(&data()), Sec::Terms);
        assert!(
            new.contains(&"bon-cap".into()) && new.contains(&"rows:thuat_ngu:1".into()),
            "{new:?}"
        );
        assert_eq!(thousands(1_234_567), "1.234.567");
    }
}

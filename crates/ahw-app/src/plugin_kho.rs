//! G18c: the knowledge store tab of a plugin: its lists, one panel to add or change an entry, and an
//! undo right after each change. The panel sits beside the list when the area is 860 px wide or more
//! and covers it below that. Where each list stands is in `plugin_kho_muc` (G18i).

use ahw_core::format::{DateFormat, Display, fmt_date, fmt_datetime};
use ahw_core::plugin_kho::{
    Ask, Company, CompanySource, Group, GroupAsks, Kho, Like, Material, Relation, Rule, Sheet,
    Word, change_stdin, company, fold, loose, short,
};
use ahw_core::plugin_kho_bc::PROOF;
use ahw_core::plugin_kho_du::{Diff, Trace, query};
use ahw_core::settings::{Settings, SettingsStore};
use dioxus::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use crate::plugin_bang_filters::chevron;
use crate::plugin_dl::{DATA, KnowLink, Known, Ways};
use crate::plugin_kho_bang::{BendNumbers, Group as Data, KhoData, toast, use_kept_talk};
use crate::plugin_kho_bc::{
    AskBox, Desk, PEOPLE, ProofBox, ProofForm, WhoBox, trace, trace_lines, use_ask, use_proof,
};
use crate::plugin_kho_cap::{
    Four, IdButton, LevelButton, See, place_of, place_of_table, relation_id,
};
use crate::plugin_kho_cay::{TYPES, Tree};
use crate::plugin_kho_cho::Waiting;
use crate::plugin_kho_don::{KhoOrders, fault_tag};
use crate::plugin_kho_ho_so::{Go, Records};
use crate::plugin_kho_kiem::{CheckPanel, use_check};
use crate::plugin_kho_lo::Holes;
use crate::plugin_kho_loi::FaultsView;
use crate::plugin_kho_muc::{
    Facts, Focus, Nav, Part, Place, Sec, Sheet as Extra, Spot, TABS, items, scope, sheet_title,
    thousands,
};
use crate::plugin_kho_skill::{SkillTable, use_skills};
use crate::plugin_kho_so_do::{Chart, Links};
use crate::plugin_kho_tim::{Finder, To, use_words};
use crate::plugin_tab::{Run, Target};
use crate::strings::t;

pub(crate) const BOX: &str = "h-8 w-full min-w-0 rounded-lg border border-[var(--text-muted)] bg-[var(--surface)] px-2.5 placeholder:text-[var(--text-muted)] aria-[invalid=true]:border-[var(--err)]";
const AREA: &str = "min-h-36 w-full min-w-0 resize-y rounded-lg border border-[var(--text-muted)] bg-[var(--surface)] px-2.5 py-1.5 placeholder:text-[var(--text-muted)] aria-[invalid=true]:border-[var(--err)]";
pub(crate) const BTN: &str = "h-8 shrink-0 whitespace-nowrap rounded-lg border border-[var(--text-muted)] bg-[var(--surface)] px-3 font-semibold hover:bg-[var(--hover-bg)] disabled:cursor-not-allowed disabled:opacity-50";
/// A box that only shows its text.
const SHOWN: &str = "h-8 w-full min-w-0 rounded-lg border border-[var(--border-c)] bg-[var(--bg)] px-2.5 text-[var(--text-muted)]";
pub(crate) const MAIN: &str = "h-8 shrink-0 whitespace-nowrap rounded-lg border border-[var(--accent-c)] bg-[var(--accent-c)] px-3 font-semibold text-[var(--accent-fg)] hover:brightness-95 disabled:cursor-not-allowed disabled:opacity-50";
pub(crate) const SMALL: &str = "h-7 shrink-0 whitespace-nowrap rounded-lg border border-[var(--text-muted)] bg-[var(--surface)] px-2 text-xs font-semibold hover:bg-[var(--hover-bg)] disabled:cursor-not-allowed disabled:opacity-50";
pub(crate) const NOTE: &str = "text-xs text-[var(--text-muted)]";
pub(crate) const LABEL: &str = "text-xs font-semibold";
pub(crate) const CARD: &str = "rounded-lg border border-[var(--border-c)] bg-[var(--bg)] px-3 py-2";
/// Columns that matter less leave a narrow area.
pub(crate) const MINOR: &str = "hidden [@container(min-width:860px)]:table-cell";

pub(crate) const KINDS: [(&str, &str); 4] = [
    ("SS", "kho.kind_ss"),
    ("SUS", "kho.kind_sus"),
    ("AL", "kho.kind_al"),
    ("BON", "kho.kind_bon"),
];
pub(crate) const RELS: [(&str, &str); 2] =
    [("lap_lai", "kho.rel_repeat"), ("tham_khao", "kho.rel_ref")];
pub(crate) const GROUPS: [(&str, &str); 7] = [
    ("ten", "kho.group_ten"),
    ("vl", "kho.group_vl"),
    ("uon", "kho.group_uon"),
    ("lo", "kho.group_lo"),
    ("bv", "kho.group_bv"),
    ("gia", "kho.group_gia"),
    ("khac", "kho.group_khac"),
];
pub(crate) const MATERIALS: &str = "kho-ds-vat-lieu";
pub(crate) const COMPANIES: &str = "kho-ds-cong-ty";
/// Most plates one lookup shows.
const PLATES: u32 = 200;

/// The label of `value` in one of the lists above; the value itself when the list lacks it.
pub(crate) fn label_of(list: &[(&'static str, &'static str)], value: &str) -> String {
    let found = list.iter().find(|(v, _)| *v == value);
    found.map_or_else(|| value.to_owned(), |(_, key)| t(key).to_owned())
}

/// The plugin writes its history in lower case.
pub(crate) fn sentence(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

/// The lists the plugin sends whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Words,
    Materials,
    Companies,
    /// The own standards of every company, one line each.
    Standards,
    Relations,
    Plates,
    History,
}

struct Col {
    key: &'static str,
    num: bool,
    minor: bool,
}

const fn col(key: &'static str) -> Col {
    Col {
        key,
        num: false,
        minor: false,
    }
}

const fn num(key: &'static str) -> Col {
    Col {
        key,
        num: true,
        minor: false,
    }
}

const fn minor(c: Col) -> Col {
    Col { minor: true, ..c }
}

impl Tab {
    fn about(self) -> &'static str {
        t(match self {
            Tab::Words => "kho.words_about",
            Tab::Materials => "kho.materials_about",
            Tab::Companies => "kho.companies_about",
            Tab::Relations => "kho.relations_about",
            Tab::Plates => "kho.plates_about",
            Tab::History => "kho.history_about",
            Tab::Standards => "kho.standards_about",
        })
    }

    /// Title and text of an empty list.
    fn empty(self) -> (&'static str, &'static str) {
        let (a, b) = match self {
            Tab::Words => ("kho.words_none", "kho.words_none_why"),
            Tab::Materials => ("kho.materials_none", "kho.materials_none_why"),
            Tab::Companies => ("kho.companies_none", "kho.companies_none_why"),
            Tab::Relations => ("kho.relations_none", "kho.relations_none_why"),
            Tab::Plates => ("kho.plates_none", "kho.plates_none_why"),
            Tab::History => ("kho.history_none", "kho.history_none_why"),
            Tab::Standards => ("kho.standards_empty", "kho.standards_empty_why"),
        };
        (t(a), t(b))
    }

    fn search(self) -> Option<&'static str> {
        match self {
            Tab::Words => Some(t("kho.words_find")),
            Tab::Materials => Some(t("kho.materials_find")),
            Tab::Companies => Some(t("kho.companies_find")),
            Tab::Relations => Some(t("kho.relations_find")),
            Tab::Standards => Some(t("kho.standards_find")),
            _ => None,
        }
    }

    fn add(self) -> Option<&'static str> {
        match self {
            Tab::Materials => Some(t("kho.material_add")),
            Tab::Companies => Some(t("kho.company_add")),
            Tab::Relations => Some(t("kho.relation_add")),
            _ => None,
        }
    }

    fn cols(self) -> &'static [Col] {
        const WORDS: &[Col] = &[
            col("kho.c_written"),
            num("kho.c_plates"),
            minor(col("kho.c_orders")),
            col("kho.c_do"),
        ];
        const MATERIALS: &[Col] = &[
            col("kho.c_name"),
            minor(col("kho.c_grade")),
            minor(col("kho.c_kind")),
            minor(col("kho.c_family")),
            minor(col("kho.c_surface")),
            minor(col("kho.c_cut")),
            col("kho.c_thick"),
            col("kho.c_alias"),
            num("kho.c_plates"),
        ];
        const COMPANIES: &[Col] = &[
            col("kho.c_company"),
            minor(col("kho.c_level")),
            num("kho.c_rules"),
            minor(col("kho.c_merged")),
            num("kho.c_order_count"),
        ];
        const STANDARDS: &[Col] = &[
            col("kho.c_company"),
            col("kho.c_about"),
            col("kho.c_content"),
            minor(col("kho.c_basis")),
        ];
        const RELATIONS: &[Col] = &[
            col("kho.c_order"),
            col("kho.c_origin"),
            col("kho.c_type"),
            minor(col("kho.c_note")),
            col("kho.c_state"),
        ];
        const PLATES: &[Col] = &[
            col("kho.c_order"),
            col("kho.c_plate"),
            col("kho.c_material"),
            num("kho.c_t"),
            minor(num("kho.c_qty")),
            minor(col("kho.c_customer")),
            col("kho.c_warning"),
        ];
        const HISTORY: &[Col] = &[
            num("kho.c_version"),
            col("kho.c_when"),
            minor(col("kho.c_machine")),
            col("kho.c_change"),
            minor(col("kho.vet_who")),
            minor(col("kho.vet_for")),
            minor(col("kho.vet_run")),
            minor(col("kho.vet_rule")),
            minor(col("kho.vet_from")),
        ];
        match self {
            Tab::Words => WORDS,
            Tab::Materials => MATERIALS,
            Tab::Companies => COMPANIES,
            Tab::Relations => RELATIONS,
            Tab::Plates => PLATES,
            Tab::History => HISTORY,
            Tab::Standards => STANDARDS,
        }
    }

    /// How many entries, and whether they wait for a person.
    pub(crate) fn count(self, k: &Kho) -> Option<(usize, bool)> {
        match self {
            Tab::Words => Some((k.tu_la.len(), true)),
            Tab::Materials => Some((k.vat_lieu.len(), false)),
            Tab::Companies => Some((k.cong_ty.len(), false)),
            Tab::Relations => Some((k.quan_he.iter().filter(|r| waits(r)).count(), true)),
            _ => None,
        }
    }
}

/// Read by the machine, and its original order is here to compare with.
fn waits(r: &Relation) -> bool {
    r.trang_thai == "may_doc" && r.tinh_trang_goc == "co"
}

/// Colour class and words of a relation's state.
fn state_of(r: &Relation) -> (&'static str, &'static str) {
    const WARN: &str = "text-[var(--warn)]";
    match (r.trang_thai.as_str(), r.tinh_trang_goc.as_str()) {
        ("da_xac_nhan", _) => ("text-[var(--ok)]", t("kho.st_ok")),
        ("da_bac", _) => ("", t("kho.st_no")),
        (_, "co") => (WARN, t("kho.st_wait")),
        (_, "chua_ro") => (WARN, t("kho.st_many")),
        _ => (WARN, t("kho.st_missing")),
    }
}

/// `900208`, or `900208, T-1` when the relation is about one plate.
fn with_plate(order: &str, plate: &str) -> String {
    match plate {
        "" => order.to_owned(),
        p => format!("{order}, {p}"),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Cell {
    Text(String),
    Muted(String),
    Tags(Vec<String>),
    /// Opens the entry.
    Name(String),
    Company(Twig),
    /// A material the sheet no longer has.
    Gone(String),
    /// The code of an order an error was once reported on.
    Faulty(String),
    State(&'static str, String),
    /// The standard name, and the text of the CSV when it is another one.
    Material(String, Option<String>),
    /// The button of an unknown word.
    Handle,
    /// Who did it, first of the five columns of the trace. A narrow list has no room for them: they
    /// are written in the cell before.
    Trace(String, Trace),
}

/// A company in the tree of the list.
#[derive(Debug, Clone, PartialEq, Default)]
struct Twig {
    name: String,
    /// The other name; `Err` says which one is missing, `None` when the store has no names yet.
    under: Option<Result<String, &'static str>>,
    /// The level 1 it hangs from.
    up: Option<String>,
    kids: usize,
    /// What the kids are.
    kind: &'static str,
    open: bool,
    /// The search found this one itself, not the company above or under it.
    found: bool,
}

/// Which branches are open: the remembered ones, and what the current search changed.
#[derive(Debug, Clone, PartialEq, Default)]
struct Branches {
    kept: BTreeSet<String>,
    /// Pressed while searching: the other way round until the search changes.
    flipped: BTreeSet<String>,
}

/// Marks the open branches and leaves out what is under the closed ones. A branch opens by itself
/// for a level 2 that was found, and for the one whose panel is open.
fn folded(rows: Vec<Line>, branches: &Branches, picked: Option<&str>) -> Vec<Line> {
    let twig = |l: &Line| match l.cells.first() {
        Some(Cell::Company(t)) => Some(t.clone()),
        _ => None,
    };
    let auto: BTreeSet<String> = (rows.iter())
        .filter_map(|l| {
            let t = twig(l)?;
            t.up.filter(|_| t.found || l.open.as_deref() == picked)
        })
        .collect();
    let is_open = |id: &str| {
        (branches.kept.contains(id) || auto.contains(id)) != branches.flipped.contains(id)
    };
    (rows.into_iter())
        .filter(|l| twig(l).and_then(|t| t.up).is_none_or(|up| is_open(&up)))
        .map(|mut l| {
            let id = l.open.clone().unwrap_or_default();
            if let Some(Cell::Company(t)) = l.cells.first_mut() {
                t.open = t.kids > 0 && is_open(&id);
            }
            l
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
struct Line {
    /// What a click opens.
    open: Option<String>,
    cells: Vec<Cell>,
}

/// What the entries of a list that hold `find` are called, in its order.
pub(crate) fn found(k: &Kho, tab: Tab, find: &str) -> Vec<String> {
    // No date is among them.
    let display = Display {
        offset_min: 0,
        date: DateFormat::Dmy,
    };
    (lines(k, tab, find, &display).into_iter())
        .filter_map(|l| l.open)
        .collect()
}

/// The rows of a list, with only those that hold `find`.
fn lines(k: &Kho, tab: Tab, find: &str, display: &Display) -> Vec<Line> {
    // The same reading as the search across the store, whose words come here too.
    let find = loose(find);
    let has = |s: &str| find.is_empty() || loose(s).contains(&find);
    let text = |s: &str| Cell::Text(s.to_owned());
    let n = |n: i64| Cell::Text(n.to_string());
    match tab {
        Tab::Words => (k.tu_la.iter().filter(|w| has(&w.cach_viet)))
            .map(|w| Line {
                open: Some(w.cach_viet.clone()),
                cells: vec![
                    Cell::Name(w.cach_viet.clone()),
                    n(w.so_tam),
                    Cell::Tags(w.don_vi_du.clone()),
                    Cell::Handle,
                ],
            })
            .collect(),
        Tab::Materials => (k.vat_lieu.iter())
            .filter(|m| {
                has(&m.ten) || m.mac.as_deref().is_some_and(has) || m.bi_danh.iter().any(|b| has(b))
            })
            .map(|m| Line {
                open: Some(m.ten.clone()),
                cells: vec![
                    if m.left_sheet() {
                        Cell::Gone(m.ten.clone())
                    } else {
                        Cell::Name(m.ten.clone())
                    },
                    text(m.mac.as_deref().unwrap_or_default()),
                    text(m.loai.as_deref().unwrap_or_default()),
                    text(m.ho.as_deref().unwrap_or_default()),
                    text(m.be_mat.as_deref().unwrap_or_default()),
                    text(m.che_do_cat.as_deref().unwrap_or_default()),
                    match m.do_day.as_deref().unwrap_or_default() {
                        "" => Cell::Muted(t("kho.not_yet").into()),
                        d => Cell::Muted(d.to_owned()),
                    },
                    Cell::Tags(m.bi_danh.clone()),
                    n(m.so_tam),
                ],
            })
            .collect(),
        Tab::Companies => {
            // Names also match without the legal form and marks around them.
            let bare = short(&find);
            let called = |n: &str| has(n) || (!bare.is_empty() && short(n).contains(&bare));
            let hit =
                |c: &Company| c.names().any(called) || c.quy_chuan.iter().any(|q| has(&q.noi_dung));
            let rules = |n: usize| match n {
                0 => Cell::Muted("0".into()),
                q => text(&q.to_string()),
            };
            let line = |c: &Company, up: Option<String>, kids: usize| Line {
                open: Some(c.id()),
                cells: vec![
                    Cell::Company(Twig {
                        name: c.shown().to_owned(),
                        under: second_name(c),
                        up,
                        kids,
                        kind: t("kho.level_2_list"),
                        open: false,
                        found: !find.is_empty() && hit(c),
                    }),
                    text(level(c)),
                    rules(c.quy_chuan.len()),
                    Cell::Tags(other_names(c)),
                    n(c.so_don),
                ],
            };
            let mut all = Vec::new();
            for g in &k.nhom_ct {
                let whole = called(&g.ten)
                    || g.am.as_deref().is_some_and(called)
                    || g.quy_chuan.iter().any(|q| has(&q.noi_dung));
                let kids: Vec<_> = (k.members(g).chain(k.through(g)))
                    .filter(|c| whole || hit(c))
                    .map(|c| line(c, Some(g.row()), 0))
                    .collect();
                if !whole && kids.is_empty() {
                    continue;
                }
                all.push(Line {
                    open: Some(g.row()),
                    cells: vec![
                        Cell::Company(Twig {
                            name: g.ten.clone(),
                            under: g.am.clone().map(Ok),
                            up: None,
                            kids: k.members(g).count(),
                            kind: t("kho.branch"),
                            open: false,
                            found: false,
                        }),
                        text(t("kho.firm")),
                        rules(g.quy_chuan.len()),
                        Cell::Tags(vec![]),
                        n(g.so_don),
                    ],
                });
                all.extend(kids);
            }
            // A level 1 stays above a level 2 that was found.
            let alone = (k.cong_ty.iter())
                .filter(|c| k.group_of(c).is_none())
                .filter(|c| hit(c) || k.above(c).is_some_and(hit) || k.under(c).any(hit));
            all.extend(alone.map(|c| line(c, c.cap_1.clone(), k.under(c).count())));
            all
        }
        Tab::Relations => (k.quan_he.iter().filter(|r| has(&r.ma) || has(&r.ma_goc)))
            .map(|r| {
                let (tone, words) = state_of(r);
                Line {
                    open: Some(r.id()),
                    cells: vec![
                        Cell::Name(with_plate(&r.ma, &r.ten_tam)),
                        Cell::Text(with_plate(&r.ma_goc, &r.ten_tam_goc)),
                        Cell::Text(label_of(&RELS, &r.loai)),
                        text(r.chu_y.as_deref().unwrap_or_default()),
                        Cell::State(tone, words.to_owned()),
                    ],
                }
            })
            .collect(),
        Tab::Plates => (k.tam.iter().flatten())
            .map(|p| {
                let raw = p.vat_lieu.clone().unwrap_or_default();
                let material = match &p.vat_lieu_chuan {
                    Some(m) => Cell::Material(m.clone(), (*m != raw).then_some(raw)),
                    None => Cell::Text(raw),
                };
                let unknown = (p.nhom.as_ref()).filter(|_| p.khach.is_none());
                let unknown = unknown.map(|g| format!("{g} ({})", t("kho.firm_unknown_one")));
                let customer = [
                    p.khach.as_deref().or(unknown.as_deref()),
                    p.khach_2.as_deref(),
                ];
                Line {
                    open: None,
                    cells: vec![
                        if p.tung_loi {
                            Cell::Faulty(p.ma.clone())
                        } else {
                            text(&p.ma)
                        },
                        text(&p.ten),
                        material,
                        Cell::Text(
                            (p.do_day.as_ref())
                                .and_then(|d| d.as_f64())
                                .map(|d| d.to_string())
                                .unwrap_or_default(),
                        ),
                        Cell::Text(p.so_luong.map(|d| d.to_string()).unwrap_or_default()),
                        Cell::Text(
                            customer
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join(" › "),
                        ),
                        Cell::State("text-[var(--warn)]", p.canh_bao.join("; ")),
                    ],
                }
            })
            .collect(),
        Tab::History => (k.lich_su.iter())
            .map(|c| Line {
                open: None,
                cells: {
                    let trace = trace_lines(&c.vet);
                    let who = |i: usize| {
                        let words = trace.get(i).map_or(t("kho.vet_old"), |l| l.1.as_str());
                        Cell::Text(words.to_owned())
                    };
                    let mut cells = vec![
                        n(c.ban),
                        Cell::Text(
                            c.at_ms()
                                .map_or_else(|| c.luc.clone(), |ms| fmt_datetime(ms, display)),
                        ),
                        text(&c.may),
                        Cell::Text(sentence(&c.viec)),
                    ];
                    if let Cell::Text(first) = who(0) {
                        cells.push(Cell::Trace(first, c.vet.clone()));
                    }
                    cells.extend((1..5).map(who));
                    cells
                },
            })
            .collect(),
        Tab::Standards => {
            let firms = k
                .cong_ty
                .iter()
                .map(|c| (c.id(), full_name(c), &c.quy_chuan));
            let groups = (k.nhom_ct.iter()).map(|g| (g.row(), g.ten.clone(), &g.quy_chuan));
            (groups.chain(firms))
                .flat_map(|(id, name, all)| all.iter().map(move |q| (id.clone(), name.clone(), q)))
                .filter(|(_, name, q)| has(name) || has(&q.noi_dung) || has(&q.can_cu))
                .map(|(id, name, q)| Line {
                    open: Some(id),
                    cells: vec![
                        Cell::Name(name),
                        Cell::Text(label_of(&GROUPS, &q.nhom)),
                        text(&q.noi_dung),
                        text(&q.can_cu),
                    ],
                })
                .collect()
        }
    }
}

/// The columns of the materials that can be filtered: family, surface, cutting mode, bend kind.
const FILTERS: [(&str, &str); 4] = [
    ("kho-loc-ho", "kho.c_family"),
    ("kho-loc-bm", "kho.c_surface"),
    ("kho-loc-cat", "kho.c_cut"),
    ("kho-loc-loai", "kho.c_kind"),
];
/// The filter value for a material with nothing written there.
const NONE: &str = "-";

fn field(m: &Material, i: usize) -> &str {
    let v = [&m.ho, &m.be_mat, &m.che_do_cat, &m.loai][i];
    v.as_deref().unwrap_or_default()
}

/// Whether a material passes every chosen filter; an empty one asks nothing.
fn fits(m: &Material, chosen: &[String; 4]) -> bool {
    (chosen.iter().enumerate()).all(|(i, c)| match c.as_str() {
        "" => true,
        NONE => field(m, i).is_empty(),
        c => field(m, i) == c,
    })
}

/// The choices of one filter: what the materials hold there, each once.
fn values(all: &[Material], i: usize) -> BTreeSet<String> {
    (all.iter().map(|m| field(m, i)).filter(|v| !v.is_empty()))
        .map(str::to_owned)
        .collect()
}

/// What stands under the name in bold.
fn second_name(c: &Company) -> Option<Result<String, &'static str>> {
    match (&c.nhat, &c.am) {
        (Some(_), Some(am)) => Some(Ok(am.clone())),
        (Some(_), None) => Some(Err(t("kho.no_reading"))),
        (None, Some(_)) => Some(Err(t("kho.no_japanese"))),
        (None, None) => None,
    }
}

/// The merged names, and the name on the orders when neither shown name is it.
pub(crate) fn other_names(c: &Company) -> Vec<String> {
    let two = [Some(c.shown()), c.am.as_deref()];
    let own = (!two.contains(&Some(c.ten.as_str()))).then(|| c.ten.clone());
    own.into_iter().chain(c.gop.iter().cloned()).collect()
}

/// Both names on one line, for a choice or a heading.
/// The entry of the store that an order names. A company of level 2 is written `A › B` there.
fn entry_of(what: &Known, kho: &Kho, facts: &Facts) -> Option<String> {
    match what {
        Known::Firm(name) => {
            let (up, last) = match name.rsplit_once(" › ") {
                Some((up, last)) => (Some(up), last),
                None => (None, name.as_str()),
            };
            let named = |c: &&Company| {
                c.ten == *name
                    || c.ten == last
                    || c.shown() == last
                    || c.gop.iter().any(|g| g == last)
            };
            let mut all: Vec<&Company> = kho.cong_ty.iter().filter(named).collect();
            // The same name may stand under two firms.
            all.sort_by_key(|c| c.cap_1.as_deref() != up);
            all.first().map(|c| c.id())
        }
        Known::Material(name) => {
            (kho.vat_lieu.iter().find(|m| m.ten == *name)).map(|m| m.ten.clone())
        }
        Known::Work(name) => (items(Sec::Works, kho, facts, "").into_iter())
            .find(|i| i.name == *name)
            .map(|i| i.id),
        Known::Cases | Known::Fault(_) => None,
    }
}

pub(crate) fn full_name(c: &Company) -> String {
    match &c.am {
        Some(am) if am != c.shown() => format!("{} · {am}", c.shown()),
        _ => c.shown().to_owned(),
    }
}

pub(crate) fn level(c: &Company) -> &'static str {
    t(match (c.cap_1.is_some(), c.id_nhom.is_some()) {
        (true, true) => "kho.through",
        (true, false) => "kho.level_2",
        (false, true) => "kho.branch",
        (false, false) => "kho.level_1",
    })
}

/// `1.5 2 3` as numbers; `None` when one of them is no positive number.
fn thicknesses(s: &str) -> Option<Vec<f64>> {
    let mut all = (s.split_whitespace())
        .map(|w| w.parse::<f64>().ok().filter(|d| d.is_finite() && *d > 0.0))
        .collect::<Option<Vec<_>>>()?;
    all.sort_by(f64::total_cmp);
    Some(all)
}

/// The leading `SUS304`-like part of a spelling, a first guess the person can change.
fn grade(s: &str) -> String {
    let end = s.find(|c: char| !c.is_ascii_alphanumeric() && c != '-');
    match end.unwrap_or(s.len()) {
        0 => s.to_owned(),
        n => s[..n].to_owned(),
    }
}

/// What the lookup asks for. Empty boxes ask for nothing.
#[derive(Debug, Clone, PartialEq, Default)]
struct Look {
    material: String,
    from: String,
    to: String,
    company: String,
}

impl Look {
    /// `None` while a thickness is not a number yet.
    fn filter(&self) -> Option<Value> {
        let mm = |s: &str| match s.trim() {
            "" => Some(None),
            s => s.parse::<f64>().ok().filter(|d| d.is_finite()).map(Some),
        };
        let mut f = json!({ "gioi_han": PLATES });
        let (from, to) = (mm(&self.from)?, mm(&self.to)?);
        if from.is_some() || to.is_some() {
            f["do_day"] = json!({ "tu": from, "den": to });
        }
        if !self.material.trim().is_empty() {
            f["vat_lieu"] = json!([self.material.trim()]);
        }
        if !self.company.trim().is_empty() {
            f["khach"] = self.company.trim().into();
        }
        Some(f)
    }
}

/// What to look up; `only`: the branch alone, not its whole group.
fn lookup(look: &Look, only: bool) -> Option<Value> {
    let mut f = look.filter()?;
    if only && f.get("khach").is_some() {
        f["chi_chi_nhanh"] = true.into();
    }
    Some(f)
}

/// What the panel shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Open {
    Entry(String),
    New,
    NewGroup,
    /// A standard of the company or group `.0`: a new one, or the one with this id.
    Rule(String, Option<i64>),
}

/// A change on its way: the answer count when it was sent, and what the panel shows once it is made.
#[derive(Clone, PartialEq)]
struct Sent {
    rev: u32,
    then: Option<Open>,
}

/// A change a panel asks for: the plugin's tool, its arguments, what to show after it.
pub(crate) type Act = (&'static str, Value, Option<Open>);

/// A box and what is wrong with it.
pub(crate) type Wrong = Option<(String, String)>;

pub(crate) fn focus(selector: &str) {
    let selector = Value::from(selector).to_string();
    let _ = document::eval(&format!(
        "requestAnimationFrame(() => document.querySelector({selector})?.focus())"
    ));
}

/// The button of the row that opened a panel; the list itself when that row is gone.
pub(crate) fn focus_row(id: &str) {
    // A JSON string is a CSS string too: both escape quotes and backslashes the same way.
    let row = format!("[data-k={}] button:not([aria-expanded])", Value::from(id));
    let row = Value::from(row).to_string();
    let _ = document::eval(&format!(
        "requestAnimationFrame(() => (document.querySelector({row}) ?? document.querySelector('#kho-khung'))?.focus())"
    ));
}

#[component]
pub fn KhoScreen(
    title: String,
    /// `None` while the first answer is on its way, or when it did not come (`lost`).
    kho: Option<Kho>,
    lost: Option<String>,
    run: EventHandler<Run>,
    on_retry: EventHandler<()>,
    disabled: bool,
    /// Goes up with every answer of the plugin.
    #[props(default)]
    rev: u32,
    /// The tab it opens with.
    #[props(default)]
    first: usize,
) -> Element {
    let display = crate::display::use_display();
    let settings = try_use_context::<Arc<SettingsStore>>();
    // Who writes, for every part of the screen that sends a change.
    let desk = use_context_provider(|| {
        Desk::new((settings.as_ref()).map_or_else(String::new, |s| s.get().person.clone()))
    });
    // Each tab keeps the section that was open in it.
    let mut places: Signal<Vec<Place>> =
        use_signal(|| TABS.iter().map(|p| Place::first(*p)).collect());
    let mut part = use_signal(|| first);
    let mut place = places.read()[part()].clone();
    let sec = place.sec;
    // The entry whose record is shown, and whether it covers the list on a narrow screen.
    let mut pick: Signal<Option<String>> = use_signal(|| None);
    let mut cover = use_signal(|| false);
    // What the search of a data table starts with, and that of the chats.
    let mut start = use_signal(String::new);
    let mut start_chat = use_signal(String::new);
    // Goes up with each change made here: the record asks the store again.
    let mut stamp = use_signal(|| 0u32);
    let mut facts = use_signal(Facts::default);
    let four_levels = facts.read().four_levels();
    // An older store has no levels to show: its first table stands there.
    if !four_levels && matches!(place.spot, Spot::Four(_) | Spot::Map) {
        place.spot = Spot::Main;
    }
    let mut asks = facts.read().queries(sec);
    if four_levels {
        asks.push(query("nguoi", PROOF, json!({ "hanh_dong": "nguoi" })));
    }
    let base = use_kept_talk(
        asks,
        kho.as_ref(),
        rev,
        disabled,
        run,
        use_callback(|()| {}),
    );
    let skills = use_skills(sec == Sec::Skills);
    use_effect(move || {
        let mut next = Facts::read(&base.data.read());
        next.skills = skills();
        if *facts.peek() != next {
            facts.set(next);
        }
    });
    use_effect(use_reactive!(|four_levels| {
        let mut on = desk.on;
        if *on.peek() != four_levels {
            on.set(four_levels);
        }
    }));
    // The search across the store and the quick check: at the top of every section.
    let words = use_words();
    let check = use_check();
    let mut top_asks = vec![];
    if four_levels {
        top_asks.extend(words.query());
        top_asks.extend(check.queries(&facts.read()));
    }
    let top_waits = !top_asks.is_empty();
    let top = use_kept_talk(
        top_asks,
        kho.as_ref(),
        rev,
        disabled || !base.settled,
        run,
        use_callback(move |()| {
            base.again.call(());
            stamp += 1;
            check.answered();
        }),
    );
    // One run at a time: a part that asks for itself waits for the tree and for the search.
    let busy = disabled || !base.settled || (top_waits && !top.settled);
    let made = use_callback(move |()| {
        base.again.call(());
        top.again.call(());
    });
    let sheet = place.sheet(&facts.read());
    let records = facts.read().has_records(sec) && sheet.is_none() && !place.as_table;
    let listed = match (&sheet, sec) {
        (Some(Extra::Standards), _) => Some(Tab::Standards),
        (Some(Extra::Plates), _) => Some(Tab::Plates),
        (Some(Extra::Links), _) => Some(Tab::Relations),
        (Some(Extra::History), _) => Some(Tab::History),
        (None, Sec::Materials) => Some(Tab::Materials),
        (None, Sec::Firms) => Some(Tab::Companies),
        (None, Sec::Waiting) => Some(Tab::Words),
        _ => None,
    };

    let mut open: Signal<Option<Open>> = use_signal(|| None);
    let mut find = use_signal(String::new);
    let mut chosen: Signal<[String; 4]> = use_signal(Default::default);
    let mut look = use_signal(Look::default);
    let mut only = use_signal(|| false);
    let keep_name = {
        let settings = settings.clone();
        use_callback(move |person: String| {
            if let Some(s) = &settings {
                let next = Settings { person, ..s.get() };
                if let Err(e) = s.save(next) {
                    eprintln!("settings.json: {e}");
                }
            }
        })
    };
    let mut branches = use_signal(|| Branches {
        kept: (settings.iter().flat_map(|s| s.get().open_companies)).collect(),
        ..Branches::default()
    });
    let toggle = use_callback(move |id: String| {
        let mut b = branches.write();
        let searching = !find.peek().is_empty();
        let set = if searching {
            &mut b.flipped
        } else {
            &mut b.kept
        };
        if !set.remove(&id) {
            set.insert(id);
        }
        if let Some(s) = settings.as_ref().filter(|_| !searching) {
            let mut next = s.get();
            next.open_companies = b.kept.iter().cloned().collect();
            if let Err(e) = s.save(next) {
                eprintln!("settings.json: {e}");
            }
        }
    });
    let search = use_callback(move |text: String| {
        find.set(text);
        branches.write().flipped.clear();
    });
    // The lookup the plates on the screen belong to.
    let mut looked: Signal<Option<Value>> = use_signal(|| None);
    let mut sent: Signal<Option<Sent>> = use_signal(|| None);
    let mut refused: Signal<Option<String>> = use_signal(|| None);
    let mut undo: Signal<Option<(i64, String)>> = use_signal(|| None);

    let send = use_callback(move |stdin: Value| {
        run.call(Run {
            section: None,
            target: Target::Query(stdin),
            values: vec![],
        });
    });
    let change = use_callback(move |(tool, args, then): Act| {
        refused.set(None);
        undo.set(None);
        sent.set(Some(Sent { rev, then }));
        send.call(change_stdin(tool, args, looked.peek().clone()));
    });
    let act = use_callback(move |what: Act| desk.send(what, change));

    // The answer of a change: made, the panel moves on; refused, it stays with what was typed.
    let named = (kho.as_ref()).and_then(|k| Some((k.loi.clone()?, k.loi_o.clone())));
    use_effect(use_reactive!(|named| {
        let mut last = desk.refusal;
        if let Some(n) = named.filter(|n| *last.peek() != *n) {
            last.set(n);
        }
    }));
    let said = kho.as_ref().map(|k| (k.loi.clone(), k.xong.clone()));
    use_effect(use_reactive!(|(rev, disabled, said)| {
        if disabled {
            return;
        }
        let Some(s) = sent.take() else { return };
        // The run failed: the tab says why above the lists.
        if s.rev == rev {
            return;
        }
        let (loi, xong) = said.unwrap_or_default();
        if loi.is_some() {
            refused.set(loi);
            return;
        }
        made.call(());
        stamp += 1;
        if s.then != *open.peek() {
            focus(if s.then.is_some() {
                "#kho-ben-ten"
            } else {
                "#kho-khung"
            });
        }
        match &s.then {
            Some(Open::Entry(id) | Open::Rule(id, _)) => pick.set(Some(id.clone())),
            _ => cover.set(false),
        }
        open.set(s.then);
        if let Some(d) = xong {
            let ban = d.ban;
            undo.set(Some((ban, sentence(&d.viec))));
            spawn(async move {
                tokio::time::sleep(Duration::from_secs(8)).await;
                if undo.peek().as_ref().is_some_and(|u| u.0 == ban) {
                    undo.set(None);
                }
            });
        }
    }));

    // The lookup follows the boxes, a moment after the last key.
    let plates = listed == Some(Tab::Plates);
    let wanted = plates.then(|| lookup(&look(), only())).flatten();
    let ready = kho.is_some() && !busy;
    use_effect(use_reactive!(|(wanted, ready)| {
        let Some(f) = wanted.filter(|f| ready && looked.peek().as_ref() != Some(f)) else {
            return;
        };
        spawn(async move {
            tokio::time::sleep(Duration::from_millis(350)).await;
            let now = lookup(&look.peek(), *only.peek());
            let here = &places.peek()[*part.peek()].spot;
            if *here == Spot::Sheet(Extra::Plates)
                && now.as_ref() == Some(&f)
                && looked.peek().as_ref() != Some(&f)
            {
                looked.set(Some(f.clone()));
                send.call(json!({ "tra": f }));
            }
        });
    }));

    let clear = use_callback(move |()| {
        open.set(None);
        refused.set(None);
        search.call(String::new());
        chosen.set(Default::default());
    });
    // To a place, and there to one entry: a record, the material of the lookup, a word of a table.
    let jump = use_callback(move |(to, id): Go| {
        let mut aim = desk.aim;
        aim.set(false);
        let at = (TABS.iter().position(|p| *p == to.sec.part())).unwrap_or_default();
        clear.call(());
        check.close();
        start.set(String::new());
        start_chat.set(String::new());
        pick.set(None);
        cover.set(id.is_some());
        match (&to.spot, id) {
            (Spot::Sheet(Extra::Plates), Some(material)) => look.set(Look {
                material,
                ..Look::default()
            }),
            (Spot::Sheet(Extra::Links), Some(id)) => open.set(Some(Open::Entry(id))),
            (Spot::Sheet(_), id) => start.set(id.unwrap_or_default()),
            (_, id)
                if to.as_table
                    && (facts.peek().records(to.sec).is_some()
                        || matches!(to.sec, Sec::Orders | Sec::Skills)) =>
            {
                start.set(id.unwrap_or_default());
            }
            (_, Some(id)) if to.as_table => open.set(Some(Open::Entry(id))),
            (_, id) => {
                if id.is_some() {
                    focus("#kho-ve-ds");
                }
                pick.set(id);
            }
        }
        part.set(at);
        places.write()[at] = to;
    });
    let go = use_callback(move |to: Place| jump.call((to, None)));
    let mut to_table = use_signal(|| false);
    // From the search across the store: to the row, or to a list with the words in its search.
    let follow = use_callback(move |to: To| {
        let (table, place, words) = match to {
            To::Entry(to) => {
                let is_record = to.1.is_some() && to.0.spot == Spot::Main;
                jump.call(to);
                let mut aim = desk.aim;
                return aim.set(is_record);
            }
            To::Table {
                table,
                place,
                words,
            } => (table, place, words),
        };
        let listed = matches!(place.spot, Spot::Sheet(Extra::Standards | Extra::Links))
            || (place.as_table && matches!(place.sec, Sec::Materials | Sec::Firms));
        if listed {
            jump.call((place, None));
            search.call(words);
        } else if table == "chat" {
            jump.call((place, None));
            start_chat.set(words);
        } else {
            jump.call((place, Some(words)));
        }
        to_table.set(true);
    });
    // Not before the table is there: the frame of the page that was open goes away with the focus.
    use_effect(move || {
        if to_table() {
            to_table.set(false);
            focus("#kho-khung");
        }
    });
    // Where the page of the levels was opened from, to go back to the very same row.
    let chart = use_signal(Chart::default);
    let mut from: Signal<Option<Go>> = use_signal(|| None);
    let all = kho.clone();
    let see = use_callback(move |focus_on: Focus| {
        let here = places.peek()[*part.peek()].clone();
        if !matches!(here.spot, Spot::Four(_)) && focus_on != Focus::All {
            let row = match &focus_on {
                Focus::Entry(ma) => {
                    let by_id = matches!(here.spot, Spot::Sheet(Extra::Data(_) | Extra::Missing))
                        || (here.as_table && facts.peek().records(here.sec).is_some());
                    if by_id {
                        Some(ma.clone())
                    } else {
                        (all.as_ref())
                            .and_then(|k| place_of(ma, k, &facts.peek()))
                            .and_then(|to| to.1)
                    }
                }
                _ => None,
            };
            from.set(Some((here, row)));
        }
        if focus_on == Focus::All {
            from.set(None);
        }
        let lit = matches!(focus_on, Focus::Table(_));
        jump.call((Place::new(Sec::Levels, Spot::Four(focus_on)), None));
        focus(if lit { ".kt-sang" } else { "#kho-cap-ten" });
    });
    use_context_provider(|| See(see));
    // A name in the record of an order leads to its entry, here or from the data store (G21).
    let ways = try_use_context::<Ways>();
    let mut from_order = use_signal(|| None::<(Value, String)>);
    let mut seek = use_signal(|| None::<Known>);
    // Taken once the store has answered: the screen of a tab still loading may be drawn anew.
    let ready = kho.is_some();
    use_effect(use_reactive!(|ready| {
        if let Some(mut w) = ways
            && w.know.read().is_some()
            && ready
        {
            seek.set(w.know.take());
            from_order.set(w.back.take());
        }
    }));
    let know = use_callback(move |to: Known| seek.set(Some(to)));
    use_context_provider(|| KnowLink(know));
    let sought =
        (kho.as_ref().zip(seek())).map(|(k, what)| (entry_of(&what, k, &facts.read()), what));
    use_effect(use_reactive!(|(sought, sec)| {
        let Some((id, what)) = sought else { return };
        let (at, table, words) = match what {
            Known::Fault(ma) => {
                seek.set(None);
                return jump.call((Place::new(Sec::Faults, Spot::Main), Some(ma)));
            }
            Known::Firm(name) => (Sec::Firms, "khach", name),
            Known::Material(name) => (Sec::Materials, "vat_lieu", name),
            Known::Work(name) => (Sec::Works, "cong_doan", name),
            Known::Cases => (Sec::Cases, "truong_hop", String::new()),
        };
        let place = Place::new(at, Spot::Main);
        if sec != at {
            // The rows of a section are asked for once it is open.
            return go.call(place);
        }
        if at == Sec::Works && facts.peek().rows("cong_doan").is_empty() {
            return;
        }
        seek.set(None);
        match id {
            _ if at == Sec::Cases => {}
            Some(id) => jump.call((place, Some(id))),
            None => follow.call(To::Table {
                table: table.to_owned(),
                place: Place {
                    as_table: true,
                    ..place
                },
                words,
            }),
        }
    }));
    // Another tab opens where it was left.
    let turn = use_callback(move |to: usize| {
        let was = places.peek()[to].clone();
        go.call(was);
        focus(&format!("#{}", TABS[to].id()));
    });
    let as_table = use_callback(move |yes: bool| {
        clear.call(());
        start.set(String::new());
        cover.set(false);
        places.write()[*part.peek()].as_table = yes;
    });
    let show = use_callback(move |what: Open| {
        let first = match &what {
            Open::Entry(_) => "#kho-ben-ten",
            Open::New | Open::NewGroup | Open::Rule(..) => "#kho-ben [data-o]",
        };
        if let Open::Entry(id) = &what {
            pick.set(Some(id.clone()));
        }
        open.set(Some(what));
        refused.set(None);
        focus(first);
    });
    // Closing goes one step back: from a standard to its company, else to the list or the record.
    let close = use_callback(move |()| {
        refused.set(None);
        let was = open.take();
        match was {
            Some(Open::Rule(c, _)) => {
                open.set(Some(Open::Entry(c)));
                focus("#kho-ben-ten");
            }
            _ if records => focus("#kho-ho-so-ten"),
            Some(Open::Entry(id)) => focus_row(&id),
            _ => focus("#kho-khung"),
        }
    });
    let word_done = use_callback(move |()| {
        cover.set(false);
        focus("#kho-khung [aria-current=\"true\"]");
    });

    let approve = use_callback(move |a: Value| {
        // What stands beside the check stays as it is.
        let then = open.peek().clone();
        act.call(("cong-ty", a, then));
    });
    let end_check = use_callback(move |()| {
        check.close();
        focus("#kho-kiem-nut");
    });
    // An older store knows neither the search nor the check.
    let finds = lost.is_none() && (four_levels || facts.read().tables.is_empty());
    let waiting = kho.is_none() && lost.is_none();
    let picked = match &*open.read() {
        Some(Open::Entry(id) | Open::Rule(id, _)) => Some(id.clone()),
        _ => None,
    };
    // Only one branch of the tree is in the table.
    let branch = match &place.spot {
        Spot::Branch(b) => Some(b.clone()),
        Spot::Twig(b, g) => Some(if g.is_empty() { b.clone() } else { g.clone() }),
        _ => None,
    };
    let rows = (kho.as_ref().zip(listed).filter(|_| !records)).map(|(k, at)| {
        let mut all = lines(k, at, &find.read(), &display);
        if at == Tab::Materials {
            let chosen = chosen.read();
            all.retain(|l| {
                let m = k.vat_lieu.iter().find(|m| l.open.as_ref() == Some(&m.ten));
                m.is_none_or(|m| fits(m, &chosen))
            });
        }
        if branch.is_none() {
            return folded(all, &branches.read(), picked.as_deref());
        }
        let inside: BTreeSet<String> = (items(sec, k, &facts.read(), "").into_iter())
            .filter(|i| i.is_in(&place.spot))
            .map(|i| i.id)
            .collect();
        all.retain(|l| l.open.as_ref().is_some_and(|id| inside.contains(id)));
        // Without the lines above and under it, a company stands alone.
        for l in &mut all {
            if let Some(Cell::Company(t)) = l.cells.first_mut() {
                (t.up, t.kids) = (None, 0);
            }
        }
        all
    });
    let peers = kho.as_ref().map(|k| {
        let this = picked.as_ref().and_then(|id| k.company(id));
        let level = this.and_then(|c| c.cap_1.clone());
        (k.cong_ty.iter())
            .filter(|c| c.cap_1 == level && Some(c.id()) != picked)
            .map(|c| (c.ten.clone(), full_name(c)))
            .collect::<Vec<_>>()
    });
    let people: BTreeSet<String> = (base.data.read().get("nguoi"))
        .and_then(|v| v["nguoi"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|n| Some(n["ten"].as_str()?.to_owned()))
        .collect();
    let todo = kho.as_ref().map_or(0, |k| k.tu_la.len() as u64) + facts.read().missing.unwrap_or(0);
    // To where the page of the levels was opened from; without one, to where its entry is changed.
    let back = match &place.spot {
        Spot::Four(Focus::All) => None,
        Spot::Four(what) => from().or_else(|| match what {
            Focus::Entry(ma) => place_of(ma, kho.as_ref()?, &facts.read()),
            Focus::Table(b) => Some((place_of_table(b, &facts.read())?, None)),
            Focus::All => None,
        }),
        _ => None,
    };
    let on_back = use_callback(move |to: Go| jump.call(to));
    let limits = scope(&place, &facts.read()).map(|[a, b]| {
        rsx! {
            details { class: NOTE, "data-role": "kho-gom",
                summary { class: "cursor-pointer", {t("kho.holds")} }
                p { {t("kho.scope_in")} " {a} " {t("kho.scope_out")} " {b}" }
            }
        }
    });
    let blanks = kho.as_ref().is_some_and(Kho::by_id);
    let own = (facts.read().records(sec)).and_then(|b| facts.read().table(b).cloned());
    let title_here = match (&sheet, sec, &own) {
        (Some(s), ..) => sheet_title(s, &facts.read()),
        (None, Sec::Materials, _) => t("kho.catalog").to_owned(),
        (None, _, Some(b)) => b.nhan.clone(),
        (None, sec, None) => sec.title().to_owned(),
    };
    let title_here = match branch.as_deref() {
        // An older store cannot be asked for the rows without a branch: the table shows them all.
        Some("") if own.is_some() && !blanks => title_here,
        Some("") => format!("{title_here}: {}", t("kho.branch_blank")),
        Some(b) => format!("{title_here}: {b}"),
        None => title_here,
    };
    let level_here = place.table(&facts.read()).and_then(|b| {
        let level = facts.read().level(&b)?;
        Some(rsx! { LevelButton { table: b, level } })
    });
    let to_records = (sheet.is_none() && facts.read().has_records(sec)).then_some(as_table);
    // An ID of the table opens its row, other words start the search.
    let row_id = data_table(&sheet, sec, &facts.read())
        .filter(|b| facts.read().table_of(&start.read()) == Some(&b.ten))
        .map(|_| start());
    // The types stand as a tree, unless their rows are asked for.
    let types = sheet == Some(Extra::Data(TYPES.into()));
    let head = rsx! {
        div { class: "flex shrink-0 flex-wrap items-center gap-2",
            h2 { class: "text-base font-semibold", {title_here} }
            if types && place.as_table {
                button { class: SMALL, r#type: "button", "data-role": "kho-dang-cay", onclick: move |_| as_table.call(false), {t("kho.as_tree")} }
            }
            if let Some(back) = to_records {
                button { class: SMALL, r#type: "button", "data-role": "kho-dang-ho-so", onclick: move |_| back.call(false), {t("kho.as_records")} }
            }
            {level_here.clone()}
        }
        {limits.clone()}
    };
    rsx! {
        div {
            class: "kt relative flex min-h-0 min-w-0 flex-1 flex-col gap-3 text-[13px] [container-type:inline-size]",
            "data-role": "kho",
            div { class: "kt-dau",
                h2 { class: "truncate text-base font-semibold", {title} }
                if let (Some((id, code)), Some(mut w)) = (from_order(), ways) {
                    button {
                        class: SMALL,
                        r#type: "button",
                        "data-role": "kho-ve-don",
                        onclick: move |_| {
                            w.order.set(Some(id.clone()));
                            w.tab.call(DATA);
                        },
                        {t("kho.back_to_order")} " {code}"
                    }
                }
                if finds {
                    Finder { words, kho: kho.clone(), facts: facts(), talk: top, on_go: follow }
                    button {
                        id: "kho-kiem-nut",
                        class: SMALL,
                        r#type: "button",
                        "data-role": "kho-kiem-nhanh",
                        "aria-expanded": (check.open)().to_string(),
                        onclick: move |_| {
                            let mut open = check.open;
                            open.toggle();
                        },
                        {t("kho.k_title")}
                    }
                }
                if let Some(k) = kho.as_ref().filter(|k| k.ban > 0) {
                    span { class: "ml-auto text-xs text-[var(--text-muted)]", {t("kho.version")} " {k.ban}" }
                }
                if four_levels {
                    button {
                        class: "kt-lien min-w-0 truncate text-xs",
                        r#type: "button",
                        "data-role": "kho-nguoi",
                        title: t("kho.who_change"),
                        onclick: move |_| {
                            let mut asking = desk.asking;
                            asking.set(true);
                        },
                        {t("kho.who_is")} ": "
                        {Some((desk.person)()).filter(|p| !p.is_empty()).unwrap_or_else(|| t("kho.who_none").to_owned())}
                    }
                }
            }
            div {
                class: "flex shrink-0 gap-0.5 overflow-x-auto border-b border-[var(--border-c)]",
                role: "tablist",
                "aria-label": t("kho.parts"),
                for (i, one) in TABS.into_iter().enumerate() {
                    button {
                        id: one.id(),
                        class: if i == part() {
                            "shrink-0 whitespace-nowrap border-b-2 border-[var(--accent-c)] px-3 py-2 font-semibold text-[var(--text)] focus-visible:outline-offset-[-2px]"
                        } else {
                            "shrink-0 whitespace-nowrap border-b-2 border-transparent px-3 py-2 font-semibold text-[var(--text-muted)] hover:text-[var(--text)] focus-visible:outline-offset-[-2px]"
                        },
                        r#type: "button",
                        role: "tab",
                        "aria-selected": (i == part()).to_string(),
                        tabindex: if i == part() { "0" } else { "-1" },
                        onclick: move |_| turn.call(i),
                        onkeydown: move |e: KeyboardEvent| {
                            let step = match e.key() {
                                Key::ArrowRight => 1,
                                Key::ArrowLeft => TABS.len() - 1,
                                _ => return,
                            };
                            e.prevent_default();
                            turn.call((i + step) % TABS.len());
                        },
                        {one.title()}
                        if one == Part::Words && todo > 0 {
                            span {
                                class: "ml-1.5 inline-block min-w-5 rounded-md bg-[var(--warn)] px-1.5 text-center text-[11.5px] tabular-nums text-[var(--surface)]",
                                {thousands(todo)}
                            }
                        }
                    }
                }
            }
            datalist { id: MATERIALS,
                for m in kho.iter().flat_map(|k| &k.vat_lieu) {
                    option { key: "{m.ten}", value: m.ten.clone() }
                }
            }
            datalist { id: COMPANIES,
                for (ten, both) in peers.into_iter().flatten() {
                    option { key: "{ten}", value: ten.clone(), label: both }
                }
            }
            datalist { id: PEOPLE,
                for name in people {
                    option { key: "{name}", value: name.clone() }
                }
            }
            if sec.part().is_flat() && lost.is_none() {
                Nav { place: place.clone(), kho: kho.clone(), facts: facts(), on_go: go }
            }
            div {
                class: match (sec, cover()) {
                    _ if sheet == Some(Extra::Missing) => "kt-b3",
                    (Sec::Waiting, true) => "kt-b3 kt-cho kt-mo",
                    (Sec::Waiting, false) => "kt-b3 kt-cho",
                    _ => "kt-b3",
                },
                role: "tabpanel",
                "aria-labelledby": TABS[part()].id(),
                if let Some(why) = lost.clone() {
                    div { class: "flex min-w-0 flex-1 rounded-lg border border-[var(--border-c)] bg-[var(--surface)]",
                        div { class: "w-full px-5 py-12 text-center", role: "alert", "data-role": "plugin-tab-error",
                            h3 { class: "font-semibold", {t("kho.lost")} }
                            p { class: "mx-auto mb-3.5 mt-1 max-w-[46ch] text-[var(--text-muted)]", {t("kho.lost_why")} }
                            p { class: "mx-auto mb-3.5 max-w-[60ch] break-words text-xs text-[var(--text-muted)]", {why} }
                            button { class: MAIN, r#type: "button", "data-role": "plugin-tab-retry", onclick: move |_| on_retry.call(()), {t("plugintab.retry")} }
                        }
                    }
                } else {
                    if !sec.part().is_flat() {
                        Nav { place: place.clone(), kho: kho.clone(), facts: facts(), on_go: go }
                    }
                    if let Spot::Four(what) = place.spot.clone() {
                        Four {
                            key: "{what:?}",
                            focus: what,
                            kho: kho.clone(),
                            facts: facts(),
                            rev,
                            disabled: busy,
                            run,
                            on_back: back.map(|to| Callback::new(move |()| on_back.call(to.clone()))),
                            on_go: jump,
                        }
                    } else if place.spot == Spot::Map {
                        Links {
                            kho: kho.clone(),
                            facts: facts(),
                            rev,
                            disabled: busy,
                            run,
                            chart,
                            on_go: jump,
                        }
                    } else if sec.part() == Part::Faults && sheet.is_none() && !place.as_table {
                        FaultsView {
                            place: place.clone(),
                            kho: kho.clone(),
                            facts: facts(),
                            asked: base.settled,
                            stamp: stamp(),
                            rev,
                            disabled: busy,
                            run,
                            pick,
                            cover,
                            on_go: jump,
                            on_table: move |()| as_table.call(true),
                            on_made: made,
                        }
                    } else if sec == Sec::Skills && place.as_table {
                        SkillTable { key: "{place:?}-{start}", place: place.clone(), facts: facts(), start: start(), on_go: jump, {head} }
                    } else if records {
                        Records {
                            // Another branch is another list: its search starts empty.
                            key: "{place:?}",
                            place: place.clone(),
                            kho: kho.clone(),
                            facts: facts(),
                            stamp: stamp(),
                            rev,
                            disabled: busy,
                            display,
                            run,
                            pick,
                            cover,
                            beside: open.read().is_some(),
                            source: kho.as_ref().and_then(|k| source_words(sec, k, &display)),
                            asks: kho.as_ref().filter(|_| sec == Sec::Firms).map_or(0, waiting_asks),
                            refused: refused(),
                            act,
                            on_go: jump,
                            on_open: show,
                            on_table: move |()| as_table.call(true),
                            on_made: made,
                            on_word: word_done,
                            div { class: "flex flex-wrap items-center gap-2", {level_here} }
                            {limits}
                        }
                    } else if sheet == Some(Extra::Missing) {
                        Waiting { key: "{start}", kho: kho.clone(), facts: facts(), rev, disabled: busy, run, start: start(), on_go: jump, on_made: made, {head} }
                    } else if sheet == Some(Extra::Holes) {
                        Holes { kho: kho.clone(), rev, disabled: busy, run, on_go: jump, {head} }
                    } else if sec == Sec::Orders && sheet.is_none() {
                        KhoOrders { key: "{start}-{start_chat}", start: [start(), start_chat()], kho: kho.clone(), rev, disabled: busy, display, run, on_made: made, {head} }
                    } else if types && !place.as_table {
                        Tree {
                            key: "{start}",
                            kho: kho.clone(),
                            facts: facts(),
                            rev,
                            disabled: busy,
                            run,
                            start: start(),
                            on_go: jump,
                            on_table: move |()| as_table.call(true),
                            {head}
                        }
                    } else if let Some(b) = data_table(&sheet, sec, &facts.read()) {
                        KhoData {
                            // Another table is another screen: its search and panel start empty.
                            key: "{place:?}-{start}",
                            group: Data::of(&b),
                            one: b.ten.clone(),
                            only: branch.clone().filter(|v| blanks || !v.is_empty()).map(|v| json!({ sec.branch_column(): Some(v).filter(|v| !v.is_empty()) })),
                            start: if row_id.is_some() { String::new() } else { start() },
                            row: row_id,
                            kho: kho.clone(),
                            rev,
                            disabled: busy,
                            display,
                            run,
                            on_made: made,
                            on_record: {
                                let kho = kho.clone();
                                move |ma: String| {
                                    if let Some(to) = kho.as_ref().and_then(|k| place_of(&ma, k, &facts.peek())) {
                                        follow.call(To::Entry(to));
                                    }
                                }
                            },
                            {head}
                        }
                    } else if let Some(at) = listed {
                        section {
                            class: "flex min-w-0 flex-1 flex-col gap-2.5",
                            {head}
                            p { class: NOTE, {at.about()} }
                            if let Some(k) = kho.as_ref().filter(|_| at == Tab::Materials) {
                                SheetLine {
                                    sheet: k.bang.clone(),
                                    count: k.vat_lieu.iter().filter(|m| m.from_sheet()).count(),
                                    off: k.bang_tat,
                                    disabled,
                                    display,
                                    act,
                                }
                            }
                            if let Some(k) = kho.as_ref().filter(|_| at == Tab::Companies) {
                                CompanyLine { source: k.nguon_ct.clone(), disabled, display, act }
                                if let Some(s) = k.nguon_ct.clone().filter(|s| !s.hoi.is_empty()) {
                                    Asks { asks: s.hoi, kho: k.clone(), disabled, act }
                                }
                                if !(k.cho_nhom.don.is_empty() && k.cho_nhom.cong_ty.is_empty()) {
                                    BranchAsks { asks: k.cho_nhom.clone(), kho: k.clone(), disabled, act }
                                }
                            }
                            div { class: "flex flex-wrap items-end gap-2",
                                if let Some(hint) = at.search() {
                                    input {
                                        class: format!("{BOX} [@container(min-width:860px)]:w-[260px]"),
                                        r#type: "search",
                                        "data-role": "kho-tim",
                                        "aria-label": hint,
                                        placeholder: hint,
                                        value: find(),
                                        oninput: move |e| search.call(e.value()),
                                    }
                                }
                                if at == Tab::Materials {
                                    for (i, (id, label)) in FILTERS.into_iter().enumerate() {
                                        if let Some(all) = kho.as_ref().map(|k| values(&k.vat_lieu, i)).filter(|v| !v.is_empty()) {
                                            select {
                                                key: "{id}",
                                                class: "h-8 min-w-0 flex-[1_1_40%] rounded-lg border border-[var(--text-muted)] bg-[var(--surface)] px-2 [@container(min-width:860px)]:flex-none",
                                                id,
                                                "aria-label": "{t(\"kho.filter\")} {t(label)}",
                                                onchange: move |e| chosen.write()[i] = e.value(),
                                                option { value: "", selected: chosen.read()[i].is_empty(), "{t(label)}: {t(\"kho.all\")}" }
                                                for v in all {
                                                    option { key: "{v}", value: v.clone(), selected: chosen.read()[i] == v, {v.clone()} }
                                                }
                                                option { value: NONE, selected: chosen.read()[i] == NONE, {t("kho.not_yet")} }
                                            }
                                        }
                                    }
                                }
                                if at == Tab::Plates {
                                    LookBox { label: t("kho.c_material"), value: look().material, hint: "SUS304", list: MATERIALS,
                                        on_input: move |v| look.write().material = v }
                                    LookBox { label: t("kho.from"), value: look().from, narrow: true,
                                        on_input: move |v| look.write().from = v }
                                    LookBox { label: t("kho.to"), value: look().to, narrow: true,
                                        on_input: move |v| look.write().to = v }
                                    LookBox { label: t("kho.c_customer"), value: look().company, hint: t("kho.part_of_name"),
                                        on_input: move |v| look.write().company = v }
                                    if kho.as_ref().is_some_and(|k| !k.nhom_ct.is_empty()) {
                                        label { class: "flex h-8 items-center gap-1.5",
                                            input {
                                                r#type: "checkbox",
                                                "data-role": "kho-chi-chi-nhanh",
                                                checked: only(),
                                                onchange: move |e| only.set(e.checked()),
                                            }
                                            {t("kho.scope_this")}
                                        }
                                    }
                                }
                                if at == Tab::Companies && !waiting {
                                    button {
                                        class: format!("{BTN} [@container(min-width:860px)]:ml-auto"),
                                        r#type: "button",
                                        "data-role": "kho-them-nhom",
                                        onclick: move |_| show.call(Open::NewGroup),
                                        {t("kho.firm_add")}
                                    }
                                }
                                if let Some(words) = at.add().filter(|_| !waiting) {
                                    button {
                                        class: if at == Tab::Companies { MAIN.to_owned() } else { format!("{MAIN} [@container(min-width:860px)]:ml-auto") },
                                        r#type: "button",
                                        "data-role": "kho-them",
                                        onclick: move |_| show.call(Open::New),
                                        {words}
                                    }
                                }
                            }
                            div {
                                id: "kho-khung",
                                class: "min-h-0 flex-1 overflow-auto rounded-lg border border-[var(--border-c)] bg-[var(--surface)]",
                                tabindex: "0",
                                "aria-label": t("kho.list"),
                                match rows {
                                    Some(rows) if rows.is_empty() => rsx! {
                                        Nothing {
                                            tab: at,
                                            filtered: !find.read().is_empty() || branch.is_some()
                                                || (at == Tab::Plates && look() != Look::default())
                                                || (at == Tab::Materials && *chosen.read() != <[String; 4]>::default()),
                                            loading: at == Tab::Plates && kho.as_ref().is_some_and(|k| k.tam.is_none()),
                                            on_clear: move |()| { search.call(String::new()); look.set(Look::default()); chosen.set(Default::default()); },
                                            on_add: move |()| show.call(Open::New),
                                        }
                                    },
                                    rows => rsx! {
                                        Rows { tab: at, rows, beside: open.read().is_some(), picked: picked.clone(), on_toggle: toggle, on_open: move |id: String| {
                                            if at == Tab::Standards {
                                                // They are changed in the record of their company.
                                                jump.call((Place::new(Sec::Firms, Spot::Main), Some(id)));
                                            } else {
                                                show.call(Open::Entry(id));
                                            }
                                        } }
                                    },
                                }
                            }
                            if at == Tab::Plates && kho.as_ref().is_some_and(|k| k.cat_bot == Some(true)) {
                                p { class: NOTE, role: "status", {t("kho.cut")} }
                            }
                        }
                    } else {
                        section { class: "flex min-w-0 flex-1 flex-col",
                            p { class: "px-5 py-12 text-center text-[var(--text-muted)]", role: "status", "aria-busy": (!base.settled).to_string(),
                                {t(if base.settled { "kho.tables_none" } else { "plugintab.loading" })}
                            }
                        }
                    }
                }
                if let (Some(k), Some(what), Some(tab)) = (kho.clone(), open(), listed) {
                    Side {
                        // Another entry is another panel: its boxes start from that entry. A new version
                        // of the same entry keeps what is being typed.
                        key: "{what:?}",
                        kho: k,
                        tab,
                        what,
                        refused: refused(),
                        disabled,
                        display,
                        act,
                        show,
                        close,
                        live: (rev, run),
                    }
                }
                if let Some(k) = kho.clone().filter(|_| finds && (check.open)()) {
                    CheckPanel { check, kho: k, facts: facts(), talk: top, disabled: busy, approve, turned: refused(), on_go: follow, close: end_check }
                }
            }
            if (base.lost)() && lost.is_none() {
                p { class: "flex shrink-0 items-center gap-2 text-[var(--err)]", role: "alert",
                    {t("kho.ask_failed")}
                    button { class: SMALL, r#type: "button", onclick: move |_| base.again.call(()), {t("plugintab.retry")} }
                }
            } else if let Some(why) = (base.refused)().filter(|_| facts.read().tables.is_empty()) {
                p { class: "shrink-0 text-[var(--err)]", role: "alert", {why} }
            }
            {toast(top, busy)}
            if (desk.asking)() {
                WhoBox { desk, keep: keep_name }
            }
            if let Some((ban, what)) = undo() {
                Toast {
                    what,
                    disabled,
                    undo: (ban > 0).then(|| Callback::new(move |()| act.call(("tu-vung", json!({ "hanh_dong": "hoan-tac", "ban": ban }), open.peek().clone())))),
                }
            }
            // A refused undo has no panel to say it in.
            if let Some(why) = refused().filter(|_| open.read().is_none() && !(check.open)() && !(records && sec == Sec::Waiting)) {
                p { class: "shrink-0 text-[var(--err)]", role: "alert", {why} }
            }
        }
    }
}

/// The data table a place shows.
fn data_table(
    sheet: &Option<Extra>,
    sec: Sec,
    facts: &Facts,
) -> Option<ahw_core::plugin_kho_du::Table> {
    match sheet {
        Some(Extra::Data(b)) => facts.table(b),
        Some(_) => None,
        None => facts.table(facts.records(sec)?),
    }
    .cloned()
}

/// Where the entries of a section come from, for the line above its list.
fn source_words(sec: Sec, k: &Kho, display: &Display) -> Option<String> {
    match sec {
        Sec::Materials if k.bang_tat => Some(t("kho.sheet_off").to_owned()),
        Sec::Materials => (k.bang.as_ref()).map(|s| {
            let n = k.vat_lieu.iter().filter(|m| m.from_sheet()).count();
            sheet_words(s, n, display)
        }),
        Sec::Firms => k.nguon_ct.as_ref().map(|s| firm_words(s, display)),
        _ => None,
    }
}

/// Questions about companies that wait for a person.
fn waiting_asks(k: &Kho) -> usize {
    let source = k.nguon_ct.as_ref().map_or(0, |s| s.hoi.len());
    source + k.cho_nhom.don.len() + k.cho_nhom.cong_ty.len()
}

/// The line about the change just made, with its undo.
#[component]
pub(crate) fn Toast(what: String, disabled: bool, undo: Option<Callback<()>>) -> Element {
    rsx! {
        div {
            class: "absolute inset-x-3 top-12 z-30 flex items-center justify-between gap-3.5 rounded-lg bg-[var(--text)] py-2 pl-4 pr-2.5 text-[var(--bg)] [@container(min-width:860px)]:inset-x-auto [@container(min-width:860px)]:bottom-5 [@container(min-width:860px)]:left-1/2 [@container(min-width:860px)]:top-auto [@container(min-width:860px)]:-translate-x-1/2",
            role: "status",
            "data-role": "kho-bao",
            span { class: "line-clamp-2 min-w-0 break-words", {what} }
            if let Some(undo) = undo {
                button {
                    class: "shrink-0 whitespace-nowrap rounded-md border border-current px-2.5 py-0.5 font-semibold disabled:opacity-50",
                    r#type: "button",
                    "data-role": "kho-hoan-tac",
                    disabled,
                    onclick: move |_| undo.call(()),
                    {t("kho.undo")}
                }
            }
        }
    }
}

#[component]
fn LookBox(
    label: &'static str,
    value: String,
    #[props(default)] hint: &'static str,
    #[props(default)] list: Option<&'static str>,
    #[props(default)] narrow: bool,
    on_input: EventHandler<String>,
) -> Element {
    rsx! {
        label { class: if narrow { "flex min-w-0 flex-[1_1_40%] flex-col gap-1 [@container(min-width:860px)]:w-20 [@container(min-width:860px)]:flex-none" } else { "flex min-w-0 flex-[1_1_40%] flex-col gap-1 [@container(min-width:860px)]:w-48 [@container(min-width:860px)]:flex-none" },
            span { class: LABEL, {label} }
            input {
                class: BOX,
                inputmode: if narrow { "decimal" } else { "text" },
                autocomplete: "off",
                placeholder: hint,
                list,
                value,
                oninput: move |e| on_input.call(e.value()),
            }
        }
    }
}

#[component]
fn Nothing(
    tab: Tab,
    filtered: bool,
    loading: bool,
    on_clear: EventHandler<()>,
    on_add: EventHandler<()>,
) -> Element {
    let (title, why) = tab.empty();
    if loading {
        return rsx! {
            p { class: "px-5 py-12 text-center text-[var(--text-muted)]", role: "status", {t("plugintab.loading")} }
        };
    }
    rsx! {
        div { class: "px-5 py-12 text-center", "data-role": "kho-trong",
            h3 { class: "font-semibold", {if filtered { t("kho.no_match") } else { title }} }
            p { class: "mx-auto mb-3.5 mt-1 max-w-[46ch] text-[var(--text-muted)]", {if filtered { t("kho.no_match_why") } else { why }} }
            if filtered {
                button { class: BTN, r#type: "button", onclick: move |_| on_clear.call(()), {t("kho.clear")} }
            } else if let Some(words) = tab.add() {
                button { class: MAIN, r#type: "button", onclick: move |_| on_add.call(()), {words} }
            }
        }
    }
}

/// A company stands on one line for each of its standards; elsewhere an entry has one line.
fn row_key(tab: Tab, line: &Line, at: usize) -> String {
    match &line.open {
        Some(id) if tab != Tab::Standards => id.clone(),
        _ => at.to_string(),
    }
}

/// The table; without `rows`, its loading shape.
#[component]
fn Rows(
    tab: Tab,
    rows: Option<Vec<Line>>,
    picked: Option<String>,
    /// A panel stands beside the table: the merged names leave their room to the counts.
    #[props(default)]
    beside: bool,
    on_open: EventHandler<String>,
    on_toggle: Callback<String>,
) -> Element {
    let cols = tab.cols();
    let busy = rows.is_none().to_string();
    let hide = |c: &Col| match c.minor {
        true if beside && c.key == "kho.c_merged" => "hidden",
        true => MINOR,
        false => "",
    };
    let head = |c: &Col| {
        let num = if c.num { "text-right" } else { "text-left" };
        let hide = hide(c);
        format!(
            "sticky top-0 whitespace-nowrap bg-[var(--surface)] px-3 py-2 text-xs font-semibold text-[var(--text-muted)] shadow-[inset_0_-1px_0_var(--border-c)] {num} {hide}"
        )
    };
    let cell = |c: &Col| {
        let num = if c.num { "text-right tabular-nums" } else { "" };
        let hide = hide(c);
        format!("border-t border-[var(--border-c)] px-3 py-1.5 align-middle {num} {hide}")
    };
    rsx! {
        table { class: "w-full border-collapse", "data-role": "kho-bang", "aria-busy": busy,
            thead {
                tr {
                    for c in cols {
                        th { class: head(c), scope: "col", {t(c.key)} }
                    }
                }
            }
            tbody {
                if let Some(all) = rows {
                    for (r, line) in all.into_iter().enumerate() {
                        // By what it shows: a row keeps its place in the page when a branch above it opens.
                        Row { key: "{row_key(tab, &line, r)}", line, classes: cols.iter().map(cell).collect::<Vec<_>>(), picked: picked.clone(), on_open, on_toggle }
                    }
                } else {
                    for r in 0..8 {
                        tr { key: "{r}",
                            for c in cols {
                                td { class: cell(c),
                                    i { class: "block h-3 rounded bg-[var(--hover-bg)]" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn Row(
    line: Line,
    classes: Vec<String>,
    picked: Option<String>,
    on_open: EventHandler<String>,
    on_toggle: Callback<String>,
) -> Element {
    let id = line.open;
    let narrow = line
        .cells
        .windows(2)
        .enumerate()
        .find_map(|(i, w)| match &w[1] {
            Cell::Trace(_, v) => Some((i, v.clone())),
            _ => None,
        });
    let class = match &id {
        Some(i) if picked.as_ref() == Some(i) => "cursor-pointer bg-[var(--hover-bg)]",
        Some(_) => "cursor-pointer hover:bg-[var(--hover-bg)]",
        None => "",
    };
    rsx! {
        // The mouse presses anywhere; the keyboard presses the button of the name, whose click comes up here.
        tr {
            class,
            "data-k": id.clone(),
            onclick: {
                let id = id.clone();
                move |_| if let Some(id) = id.clone() { on_open.call(id) }
            },
            for (i, (cell, class)) in line.cells.into_iter().zip(classes).enumerate() {
                td { class,
                    match cell {
                        Cell::Text(s) | Cell::Trace(s, _) => rsx! { {s} },
                        Cell::Muted(s) => rsx! { span { class: "text-[var(--text-muted)]", {s} } },
                        Cell::State(tone, s) => rsx! { span { class: format!("whitespace-nowrap font-semibold {tone}"), {s} } },
                        Cell::Tags(all) => rsx! {
                            for s in all {
                                span { class: "my-px mr-1 inline-block whitespace-nowrap rounded-md border border-[var(--border-c)] bg-[var(--bg)] px-2", {s} }
                            }
                        },
                        Cell::Name(s) => rsx! {
                            button { class: "py-0.5 text-left font-semibold hover:underline", r#type: "button", {s} }
                        },
                        Cell::Company(twig) => rsx! { Branch { twig, id: id.clone().unwrap_or_default(), on_toggle } },
                        Cell::Gone(s) => rsx! {
                            button { class: "py-0.5 text-left font-semibold hover:underline", r#type: "button", {s} }
                            span { class: "ml-2 inline-block whitespace-nowrap rounded-md border border-[var(--warn)] px-2 text-xs text-[var(--warn)]", {t("kho.sheet_gone")} }
                        },
                        Cell::Faulty(s) => rsx! { {s} {fault_tag(true)} },
                        Cell::Material(s, raw) => rsx! {
                            {s}
                            if let Some(raw) = raw {
                                span { class: "text-[var(--text-muted)]", " (CSV: {raw})" }
                            }
                        },
                        Cell::Handle => rsx! { button { class: SMALL, r#type: "button", {t("kho.handle")} } },
                    }
                    if let Some((_, v)) = narrow.as_ref().filter(|n| n.0 == i) {
                        div { class: "mt-1 [@container(min-width:860px)]:hidden", {trace(v)} }
                    }
                }
            }
        }
    }
}

/// The arrow of a branch, the line down to a level 2, and the two names.
#[component]
fn Branch(twig: Twig, id: String, on_toggle: Callback<String>) -> Element {
    let words = match (id.starts_with("nhom:"), twig.open) {
        (true, true) => "kho.firm_fold",
        (true, false) => "kho.firm_unfold",
        (false, true) => "kho.fold",
        (false, false) => "kho.unfold",
    };
    rsx! {
        div { class: if twig.up.is_some() { "relative flex min-w-0 items-start pl-14" } else { "flex min-w-0 items-start gap-1" },
            if twig.up.is_some() {
                // Reaches over the padding of the cell, so the lines of two rows meet.
                span { class: "absolute -inset-y-2 left-4 w-px bg-[var(--text-muted)] opacity-50", "aria-hidden": "true" }
            } else {
                // One width for every level 1: on a phone the arrow grows for the finger, the names stay in line.
                span { class: "flex w-8 shrink-0 justify-center",
                    if twig.kids > 0 {
                        button {
                            class: "flex h-8 w-8 shrink-0 items-center justify-center rounded-md hover:bg-[var(--hover-bg)]",
                            r#type: "button",
                            "data-role": "kho-nhanh",
                            "aria-expanded": twig.open.to_string(),
                            "aria-label": format!("{} {}", t(words), twig.name),
                            onclick: move |e| {
                                e.stop_propagation();
                                on_toggle.call(id.clone());
                            },
                            {chevron(twig.open)}
                        }
                    }
                }
            }
            div { class: "min-w-0 py-0.5",
                button { class: "break-words text-left font-semibold hover:underline", r#type: "button", {twig.name} }
                if twig.kids > 0 {
                    span { class: "ml-1.5 tabular-nums text-[var(--text-muted)]", title: twig.kind, "({twig.kids})" }
                }
                match twig.under {
                    Some(Ok(name)) => rsx! { p { class: "break-words text-xs text-[var(--text-muted)]", {name} } },
                    Some(Err(none)) => rsx! { p { class: "text-xs italic text-[var(--text-muted)]", {none} } },
                    None => rsx! {},
                }
            }
        }
    }
}

// ---- The panel ----

#[component]
fn Side(
    kho: Kho,
    tab: Tab,
    what: Open,
    refused: Option<String>,
    disabled: bool,
    display: Display,
    act: Callback<Act>,
    show: Callback<Open>,
    close: Callback<()>,
    /// What a panel needs to ask the server itself.
    #[props(default)]
    live: Option<(u32, EventHandler<Run>)>,
) -> Element {
    match (tab, what) {
        (Tab::Words, Open::Entry(id)) => {
            let word = kho.tu_la.iter().find(|w| w.cach_viet == id).cloned();
            rsx! { if let Some(word) = word { WordPanel { word, kho, refused, disabled, act, close } } }
        }
        (Tab::Materials, Open::New) => {
            rsx! { MaterialPanel { material: None, kho, refused, disabled, act, close } }
        }
        (Tab::Materials, Open::Entry(id)) => {
            let material = kho.vat_lieu.iter().find(|m| m.ten == id).cloned();
            rsx! { if material.is_some() { MaterialPanel { material, kho, refused, disabled, act, close, live } } }
        }
        (Tab::Companies, Open::New) => {
            rsx! { CompanyNew { kho, refused, disabled, act, close } }
        }
        (Tab::Companies, Open::NewGroup) => {
            rsx! { GroupNew { kho, refused, disabled, act, close } }
        }
        (Tab::Companies, Open::Entry(id)) => {
            if let Some(this) = kho.group(&id).cloned() {
                return rsx! { GroupPanel { this, kho, refused, disabled, display, act, show, close } };
            }
            let this = kho.company(&id).cloned();
            rsx! { if let Some(this) = this { CompanyPanel { this, kho, refused, disabled, display, act, show, close } } }
        }
        (Tab::Companies, Open::Rule(id, rule)) => {
            let owner = match kho.group(&id) {
                Some(g) => Some(Owner::of_group(g, &kho)),
                None => kho.company(&id).map(|c| Owner::of_company(c, &kho)),
            };
            rsx! { if let Some(owner) = owner { RulePanel { owner, back: id, rule, refused, disabled, act, close } } }
        }
        (Tab::Relations, Open::New) => {
            rsx! { RelationNew { kho, refused, disabled, act, close } }
        }
        (Tab::Relations, Open::Entry(id)) => {
            let this = kho.quan_he.iter().find(|r| r.id() == id).cloned();
            rsx! { if let Some(this) = this { RelationPanel { this, refused, disabled, act, close } } }
        }
        _ => rsx! {},
    }
}

/// The frame: title, scrolling body, buttons. Escape closes it.
#[component]
pub(crate) fn Panel(
    #[props(default = "kho-ben")] id: &'static str,
    title: String,
    #[props(default)] wide: bool,
    refused: Option<String>,
    close: Callback<()>,
    children: Element,
    foot: Element,
) -> Element {
    rsx! {
        aside {
            id,
            class: if wide {
                "absolute inset-0 z-20 flex min-h-0 flex-col bg-[var(--surface)] [@container(min-width:860px)]:static [@container(min-width:860px)]:w-[460px] [@container(min-width:860px)]:shrink-0 [@container(min-width:860px)]:rounded-lg [@container(min-width:860px)]:border [@container(min-width:860px)]:border-[var(--border-c)]"
            } else {
                "absolute inset-0 z-20 flex min-h-0 flex-col bg-[var(--surface)] [@container(min-width:860px)]:static [@container(min-width:860px)]:w-[370px] [@container(min-width:860px)]:shrink-0 [@container(min-width:860px)]:rounded-lg [@container(min-width:860px)]:border [@container(min-width:860px)]:border-[var(--border-c)]"
            },
            "aria-label": title.clone(),
            "data-role": "kho-ben",
            onkeydown: move |e: KeyboardEvent| {
                if e.key() == Key::Escape {
                    e.stop_propagation();
                    close.call(());
                }
            },
            header { class: "flex items-center gap-2 border-b border-[var(--border-c)] px-3.5 py-3",
                h2 { id: "{id}-ten", class: "min-w-0 break-words text-sm font-semibold", tabindex: "-1", {title.clone()} }
                button { class: format!("ml-auto {SMALL}"), r#type: "button", onclick: move |_| close.call(()), {t("kho.close")} }
            }
            div { class: "flex min-h-0 flex-1 flex-col gap-3.5 overflow-auto p-3.5", {children} }
            if let Some(why) = refused {
                p { class: "px-3.5 pb-2 text-[var(--err)]", role: "alert", "data-role": "kho-loi", {why} }
            }
            footer { class: "flex empty:hidden justify-end gap-2 border-t border-[var(--border-c)] px-3.5 py-3", {foot} }
        }
    }
}

/// Hủy and the button that sends.
#[component]
fn Foot(words: &'static str, disabled: bool, close: Callback<()>, save: Callback<()>) -> Element {
    rsx! {
        button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.cancel")} }
        button { class: MAIN, r#type: "button", "data-role": "kho-luu", disabled, onclick: move |_| save.call(()), {words} }
    }
}

/// A named text box. Enter sends the form it is in.
#[component]
pub(crate) fn Field(
    id: String,
    label: String,
    value: Signal<String>,
    wrong: Signal<Wrong>,
    #[props(default)] hint: &'static str,
    #[props(default)] list: Option<&'static str>,
    #[props(default)] decimal: bool,
    #[props(default)] fixed: bool,
    #[props(default)] tall: bool,
    #[props(default)] date: bool,
    /// What the store said about it.
    #[props(default)]
    refused: Option<String>,
    on_enter: Option<Callback<()>>,
) -> Element {
    let (mut value, mut wrong) = (value, wrong);
    // The refusal that was typed over.
    let mut past: Signal<Option<String>> = use_signal(|| None);
    use_effect(use_reactive!(|refused| {
        if refused.is_none() && past.peek().is_some() {
            past.set(None);
        }
    }));
    let own = (wrong.read().as_ref())
        .filter(|w| w.0 == id)
        .map(|w| w.1.clone());
    // The reason goes away with the text it was about.
    let marked = own.is_some();
    let bad = own.or_else(|| refused.clone().filter(|r| past.read().as_ref() != Some(r)));
    let typed = use_callback(move |v: String| {
        value.set(v);
        if marked {
            wrong.set(None);
        }
        if *past.peek() != refused {
            past.set(refused.clone());
        }
    });
    let note = format!("{id}-loi");
    let described = bad.as_ref().map(|_| note.clone());
    rsx! {
        div { class: "flex min-w-0 flex-col gap-1",
            label { class: LABEL, r#for: "{id}", {label} }
            if tall {
                textarea {
                    class: AREA,
    "data-o": "true",
                    id: "{id}",
                    rows: "6",
                    placeholder: hint,
                    "aria-invalid": bad.is_some().to_string(),
                    "aria-describedby": described,
                    value: value(),
                    oninput: move |e| typed.call(e.value()),
                }
            } else {
                input {
                    class: if fixed { SHOWN } else { BOX },
    "data-o": "true",
                    id: "{id}",
                    r#type: if date { "date" } else { "text" },
                    inputmode: if decimal { "decimal" } else { "text" },
                    autocomplete: "off",
                    placeholder: hint,
                    list,
                    readonly: fixed,
                    "aria-invalid": bad.is_some().to_string(),
                    "aria-describedby": described,
                    value: value(),
                    oninput: move |e| typed.call(e.value()),
                    onkeydown: move |e: KeyboardEvent| {
                        if let (Key::Enter, false, Some(f)) = (e.key(), e.is_composing(), on_enter) {
                            f.call(());
                        }
                    },
                }
            }
            if let Some(why) = bad {
                span { id: note, class: "text-xs text-[var(--err)]", role: "alert", {why} }
            }
        }
    }
}

#[component]
pub(crate) fn Choice(
    id: String,
    label: String,
    value: Signal<String>,
    /// Value and words of each choice.
    options: Vec<(String, String)>,
) -> Element {
    let mut value = value;
    rsx! {
        div { class: "flex min-w-0 flex-col gap-1",
            label { class: LABEL, r#for: "{id}", {label} }
            select {
                class: BOX,
    "data-o": "true",
                id: "{id}",
                onchange: move |e| value.set(e.value()),
                for (v, words) in options {
                    option { key: "{v}", value: v.clone(), selected: v == *value.read(), {words} }
                }
            }
        }
    }
}

fn choices(list: &[(&'static str, &'static str)]) -> Vec<(String, String)> {
    (list.iter())
        .map(|(v, key)| ((*v).to_owned(), t(key).to_owned()))
        .collect()
}

/// Marks a box as wrong and moves there.
pub(crate) fn say(mut wrong: Signal<Wrong>, id: impl Into<String>, why: impl Into<String>) {
    let id = id.into();
    focus(&format!("#{id}"));
    wrong.set(Some((id, why.into())));
}

/// The boxes of a material.
#[derive(Clone, Copy, PartialEq)]
struct Draft {
    name: Signal<String>,
    grade: Signal<String>,
    kind: Signal<String>,
    thick: Signal<String>,
    family: Signal<String>,
    surface: Signal<String>,
    cut: Signal<String>,
    /// The three above as they came: only a changed one is sent.
    was: Signal<[String; 3]>,
}

fn use_draft(m: Material) -> Draft {
    Draft {
        name: use_signal(|| m.ten),
        grade: use_signal(|| m.mac.unwrap_or_default()),
        kind: use_signal(|| m.loai.unwrap_or_default()),
        was: use_signal(|| {
            [&m.ho, &m.be_mat, &m.che_do_cat].map(|v| v.clone().unwrap_or_default())
        }),
        thick: use_signal(|| m.do_day.unwrap_or_default()),
        family: use_signal(|| m.ho.unwrap_or_default()),
        surface: use_signal(|| m.be_mat.unwrap_or_default()),
        cut: use_signal(|| m.che_do_cat.unwrap_or_default()),
    }
}

impl Draft {
    /// What the boxes changed of `m`.
    fn differences(&self, m: &Material) -> Vec<Diff> {
        let kind = |k: &str| label_of(&KINDS, k);
        let of = |v: &Option<String>| v.clone().unwrap_or_default();
        let all = [
            ("kho.c_grade", of(&m.mac), self.grade),
            ("kho.c_kind", of(&m.loai), self.kind),
            ("kho.thick", of(&m.do_day), self.thick),
            ("kho.c_family", of(&m.ho), self.family),
            ("kho.c_surface", of(&m.be_mat), self.surface),
            ("kho.c_cut", of(&m.che_do_cat), self.cut),
        ];
        (all.into_iter())
            .map(|(key, old, now)| (key, old, now.peek().trim().to_owned()))
            .filter(|(_, old, now)| old.trim() != now)
            .map(|(key, old, now)| match key {
                "kho.c_kind" => (t(key).to_owned(), kind(&old), kind(&now)),
                _ => (t(key).to_owned(), old, now),
            })
            .collect()
    }

    /// The arguments to send, or `None` with the bad box marked. `new`: the name must be free.
    fn read(&self, k: &Kho, new: bool, wrong: Signal<Wrong>) -> Option<Value> {
        let name = self.name.peek().trim().to_owned();
        if name.is_empty() {
            say(wrong, "kho-ten", t("kho.need_material"));
            return None;
        }
        if let Some(m) = k.material(&name).filter(|_| new) {
            say(wrong, "kho-ten", format!("{} {}", t("kho.exists"), m.ten));
            return None;
        }
        let Some(thick) = thicknesses(&self.thick.peek()) else {
            say(wrong, "kho-day", t("kho.bad_thick"));
            return None;
        };
        let mut v = json!({ "ten": name, "do_day": thick });
        for (key, s) in [("mac", self.grade), ("loai", self.kind)] {
            let s = s.peek().trim().to_owned();
            if !s.is_empty() {
                v[key] = s.into();
            }
        }
        let was = self.was.peek().clone();
        let now = [
            ("ho", self.family),
            ("be_mat", self.surface),
            ("che_do_cat", self.cut),
        ];
        for ((key, s), old) in now.into_iter().zip(was) {
            let s = s.peek().trim().to_owned();
            if s != old {
                // Emptied: the material has none any more.
                v[key] = if s.is_empty() { Value::Null } else { s.into() };
            }
        }
        Some(v)
    }
}

/// How the last read of a source went. `of`: its name, and the start of the sentence that it failed.
fn last_read(
    of: [&str; 2],
    count: &str,
    (last, good, why): (i64, Option<i64>, Option<&str>),
    display: &Display,
) -> String {
    let at = |secs: i64| fmt_datetime(u64::try_from(secs).unwrap_or(0) * 1000, display);
    let [source, failed] = of;
    match (why, good) {
        (Some(why), good) => {
            let using = match good {
                Some(g) => format!("{} {}.", t("kho.sheet_using"), at(g)),
                None => t("kho.sheet_never").to_owned(),
            };
            format!("{failed} {} ({why}). {using}", at(last))
        }
        (None, Some(g)) => format!("{source} · {count} · {} {}", t("kho.sheet_read"), at(g)),
        (None, None) => format!("{source} · {}", t("kho.sheet_never")),
    }
}

fn sheet_words(s: &Sheet, count: usize, display: &Display) -> String {
    last_read(
        [t("kho.sheet_source"), t("kho.sheet_failed")],
        &format!("{count} {}", t("kho.sheet_materials")),
        (s.luc, s.luc_duoc, s.loi.as_deref()),
        display,
    )
}

fn firm_words(s: &CompanySource, display: &Display) -> String {
    last_read(
        [t("kho.source"), t("kho.source_failed")],
        &format!("{} {}", s.so, t("kho.source_companies")),
        (s.luc, s.luc_duoc, s.loi.as_deref()),
        display,
    )
}

/// Where the companies come from, and the button that reads the price database now.
#[component]
fn CompanyLine(
    source: Option<CompanySource>,
    disabled: bool,
    display: Display,
    act: Callback<Act>,
) -> Element {
    let Some(s) = source else {
        return rsx! { p { class: NOTE, "data-role": "kho-nguon", {t("kho.source_none")} } };
    };
    let words = firm_words(&s, &display);
    let update = move |agreed: i64| {
        act.call((
            "cong-ty",
            json!({ "hanh_dong": "cap-nhat-nguon", "xac_nhan": agreed }),
            None,
        ));
    };
    rsx! {
        div {
            class: "flex flex-wrap items-center gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-2",
            "data-role": "kho-nguon",
            p { class: if s.loi.is_some() { "min-w-0 flex-[1_1_260px] break-words text-[var(--err)]" } else { "min-w-0 flex-[1_1_260px] break-words" }, {words} }
            button { class: SMALL, r#type: "button", "data-role": "kho-cap-nhat", disabled, onclick: move |_| update(0), {t("kho.source_update")} }
            if let Some(lost) = s.mat {
                button { class: SMALL, r#type: "button", "data-role": "kho-van-lay", disabled, onclick: move |_| update(lost), {t("kho.source_agree")} " {lost} " {t("kho.source_companies")} }
            }
        }
    }
}

/// Companies of the database that may be one the store has: a person says.
#[component]
fn Asks(asks: Vec<Ask>, kho: Kho, disabled: bool, act: Callback<Act>) -> Element {
    let answer = move |am: &str, what: Value| {
        let mut v = json!({ "hanh_dong": "tra-loi-nguon", "am": am });
        if let (Some(v), Value::Object(what)) = (v.as_object_mut(), what) {
            v.extend(what);
        }
        act.call(("cong-ty", v, None));
    };
    let name_of = |l: &Like| {
        let c = Company {
            ten: l.ten.clone(),
            cap_1: l.cap_1.clone(),
            ..Company::default()
        };
        let c = kho.company(&c.id()).cloned().unwrap_or(c);
        match &c.cap_1 {
            Some(up) => format!("{} ({} {up})", c.shown(), t("kho.level_2_of")),
            None => c.shown().to_owned(),
        }
    };
    rsx! {
        section {
            class: "max-h-[40%] shrink-0 overflow-auto rounded-lg border border-[var(--warn)] bg-[var(--surface)] px-3 py-2",
            "data-role": "kho-hoi",
            h3 { class: "font-semibold", {t("kho.asks")} " ({asks.len()})" }
            ul {
                for a in asks {
                    li { key: "{a.am}", class: "flex flex-wrap items-center gap-2 border-t border-[var(--border-c)] py-2 first:border-t-0",
                        p { class: "min-w-0 flex-[1_1_260px] break-words",
                            strong { {a.am.clone()} if let Some(n) = &a.nhat { " / {n}" } }
                            // None left when the one it looked like turned out to be another.
                            if !a.giong.is_empty() {
                                " " {t("kho.ask_is")} " "
                                {a.giong.iter().map(name_of).collect::<Vec<_>>().join(t("kho.ask_or"))}
                                " " {t("kho.ask_end")}
                            }
                        }
                        div { class: "flex flex-wrap gap-1.5",
                            for l in a.giong.clone() {
                                button {
                                    key: "{l.cap_1:?} {l.ten}",
                                    class: SMALL,
                                    r#type: "button",
                                    "data-role": "kho-dung",
                                    "aria-label": format!("{} {}: {}", t("kho.ask_yes"), name_of(&l), a.am),
                                    disabled,
                                    onclick: {
                                        let am = a.am.clone();
                                        let is = company(&l.ten, l.cap_1.as_deref());
                                        move |_| answer(&am, json!({ "la": is }))
                                    },
                                    if a.giong.len() == 1 { {t("kho.ask_yes")} } else { {t("kho.ask_yes")} ", " {name_of(&l)} }
                                }
                            }
                            button {
                                class: SMALL,
                                r#type: "button",
                                "aria-label": format!("{}: {}", t("kho.ask_no"), a.am),
                                disabled,
                                onclick: {
                                    let am = a.am.clone();
                                    move |_| answer(&am, json!({ "moi": true }))
                                },
                                {t("kho.ask_no")}
                            }
                            button {
                                class: SMALL,
                                r#type: "button",
                                "aria-label": format!("{}: {}", t("kho.ask_later"), a.am),
                                disabled,
                                onclick: {
                                    let am = a.am.clone();
                                    move |_| answer(&am, json!({ "de_sau": true }))
                                },
                                {t("kho.ask_later")}
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Orders that name only a group, and names that may be a branch: a person says.
#[component]
fn BranchAsks(asks: GroupAsks, kho: Kho, disabled: bool, act: Callback<Act>) -> Element {
    let n = asks.don.len() + asks.cong_ty.len();
    let branches = |id: i64| -> Vec<(String, String)> {
        (kho.nhom_ct.iter().filter(|g| g.id == id))
            .flat_map(|g| kho.members(g))
            .map(|c| (c.ten.clone(), c.shown().to_owned()))
            .collect()
    };
    let group = |id: i64| {
        let g = kho.nhom_ct.iter().find(|g| g.id == id);
        g.map(|g| g.ten.clone()).unwrap_or_default()
    };
    let send = move |v: Value| act.call(("cong-ty", v, None));
    // An answer about a name waits for its evidence.
    let proof = use_proof("kho-bc-nhom", "khach");
    let mut told: Signal<Option<(String, bool)>> = use_signal(|| None);
    let mut answer = move |ten: &str, mine: bool| {
        let mut v =
            json!({ "hanh_dong": "tra-loi-nhom", "cong_ty": company(ten, None), "thuoc": mine });
        if proof.on && *told.peek() != Some((ten.to_owned(), mine)) {
            told.set(Some((ten.to_owned(), mine)));
        } else if proof.put(&mut v) {
            send(v);
        }
    };
    rsx! {
        section {
            class: "max-h-[40%] shrink-0 overflow-auto rounded-lg border border-[var(--warn)] bg-[var(--surface)] px-3 py-2",
            "data-role": "kho-hoi-nhom",
            h3 { class: "font-semibold", {t("kho.asks")} " ({n})" }
            ul {
                for c in asks.cong_ty {
                    BranchAsk {
                        key: "{c.ten}",
                        words: format!("「{}」 {} {} {}", c.ten, t("kho.ask_branch"), group(c.id_nhom), t("kho.ask_end")),
                        about: c.ten.clone(),
                        pick: t("kho.ask_same"),
                        options: branches(c.id_nhom),
                        disabled,
                        on_pick: {
                            let ten = c.ten.clone();
                            move |to: String| send(json!({ "hanh_dong": "gop", "tu": company(&ten, None), "vao": company(&to, None) }))
                        },
                        for (words, key, value) in [(t("kho.ask_branch_new"), "thuoc", true), (t("kho.ask_branch_no"), "thuoc", false), (t("kho.ask_later"), "de_sau", true)] {
                            button {
                                key: "{words}",
                                class: SMALL,
                                r#type: "button",
                                "aria-label": format!("{words}: {}", c.ten),
                                disabled,
                                onclick: {
                                    let ten = c.ten.clone();
                                    move |_| match key {
                                        "thuoc" => answer(&ten, value),
                                        _ => send(json!({ "hanh_dong": "tra-loi-nhom", "cong_ty": company(&ten, None), "de_sau": true })),
                                    }
                                },
                                {words}
                            }
                        }
                    }
                    if let Some(mine) = told().filter(|a| a.0 == c.ten).map(|a| a.1) {
                        li { key: "{c.ten}-bc", class: "flex max-w-[460px] flex-col gap-2 pb-3",
                            p { class: LABEL, {t(if mine { "kho.ask_branch_new" } else { "kho.ask_branch_no" })} }
                            ProofBox { proof, refused: None, on_enter: None }
                            div { class: "flex justify-end gap-2",
                                button { class: SMALL, r#type: "button", onclick: move |_| told.set(None), {t("kho.cancel")} }
                                button { class: SMALL, r#type: "button", "data-role": "kho-ghi", disabled, onclick: {
                                    let ten = c.ten.clone();
                                    move |_| answer(&ten, mine)
                                }, {t("kho.write")} }
                            }
                        }
                    }
                }
                for d in asks.don {
                    BranchAsk {
                        key: "{d.id}",
                        words: format!("{} {} {} 「{}」. {}", t("kho.ask_order"), d.ma, t("kho.ask_wrote"), d.khach, t("kho.ask_which")),
                        about: d.ma.clone(),
                        pick: t("kho.ask_pick"),
                        options: branches(d.id_nhom),
                        disabled,
                        on_pick: move |to: String| send(json!({ "hanh_dong": "gan-chi-nhanh", "id_don": d.id, "cong_ty": company(&to, None) })),
                        if !d.sau {
                            button {
                                class: SMALL,
                                r#type: "button",
                                "aria-label": format!("{}: {}", t("kho.ask_later"), d.ma),
                                disabled,
                                onclick: move |_| send(json!({ "hanh_dong": "gan-chi-nhanh", "id_don": d.id, "de_sau": true })),
                                {t("kho.ask_later")}
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One question: its words, a branch to choose, other answers.
#[component]
fn BranchAsk(
    words: String,
    /// What it is about, for a screen reader.
    about: String,
    pick: &'static str,
    options: Vec<(String, String)>,
    disabled: bool,
    on_pick: EventHandler<String>,
    children: Element,
) -> Element {
    let mut to = use_signal(String::new);
    rsx! {
        li { class: "flex flex-wrap items-center gap-2 border-t border-[var(--border-c)] py-2 first:border-t-0",
            p { class: "min-w-0 flex-[1_1_260px] break-words", {words} }
            div { class: "flex min-w-0 flex-wrap gap-1.5",
                select {
                    class: "h-7 min-w-0 max-w-[220px] rounded-lg border border-[var(--text-muted)] bg-[var(--surface)] px-2 text-xs",
                    "aria-label": format!("{pick}: {about}"),
                    onchange: move |e| to.set(e.value()),
                    option { value: "", selected: to.read().is_empty(), {pick} }
                    for (v, words) in options {
                        option { key: "{v}", value: v.clone(), selected: v == *to.read(), {words} }
                    }
                }
                button {
                    class: SMALL,
                    r#type: "button",
                    "aria-label": format!("{}: {about}", t("kho.ask_set")),
                    disabled: disabled || to.read().is_empty(),
                    onclick: move |_| on_pick.call(to.peek().clone()),
                    {t("kho.ask_set")}
                }
                {children}
            }
        }
    }
}

/// Where the materials come from, how the last read went, and the button that reads it now.
#[component]
fn SheetLine(
    sheet: Option<Sheet>,
    /// The sheet was copied once: it is not read again.
    #[props(default)]
    off: bool,
    count: usize,
    disabled: bool,
    display: Display,
    act: Callback<Act>,
) -> Element {
    if off {
        return rsx! { p { class: NOTE, "data-role": "kho-bang", {t("kho.sheet_off")} } };
    }
    let Some(s) = sheet else {
        return rsx! { p { class: NOTE, "data-role": "kho-bang", {t("kho.sheet_none")} } };
    };
    let words = sheet_words(&s, count, &display);
    let update = move |agreed: i64| {
        act.call((
            "tu-vung",
            json!({ "hanh_dong": "cap-nhat-bang", "xac_nhan": agreed }),
            None,
        ));
    };
    let link = s.link.clone();
    rsx! {
        div {
            class: "flex flex-wrap items-center gap-2 rounded-lg border border-[var(--border-c)] bg-[var(--surface)] px-3 py-2",
            "data-role": "kho-bang",
            div { class: "min-w-0 flex-[1_1_260px]",
                p { class: if s.loi.is_some() { "break-words text-[var(--err)]" } else { "break-words" }, {words} }
                if !s.bo_qua.is_empty() {
                    p { class: NOTE, {t("kho.sheet_skipped")} " " {s.bo_qua.join(", ")} }
                }
            }
            button { class: SMALL, r#type: "button", "data-role": "kho-mo-bang", onclick: move |_| crate::plugin_form::open_link(&link), {t("kho.sheet_open")} }
            button { class: SMALL, r#type: "button", "data-role": "kho-cap-nhat", disabled, onclick: move |_| update(0), {t("kho.sheet_update")} }
            if let Some(lost) = s.mat {
                button { class: SMALL, r#type: "button", "data-role": "kho-van-lay", disabled, onclick: move |_| update(lost), {t("kho.sheet_agree")} " {lost} " {t("kho.sheet_materials")} }
            }
        }
    }
}

#[component]
fn MaterialFields(
    draft: Draft,
    wrong: Signal<Wrong>,
    fixed: bool,
    /// The sheet owns the kind and the thicknesses.
    #[props(default)]
    sheet: bool,
    save: Callback<()>,
) -> Element {
    let mut kinds = choices(&KINDS);
    // A kind from the catalog that this list does not know stays as it is.
    let own = use_hook(|| draft.kind.peek().clone());
    let shown = use_signal(|| label_of(&KINDS, &draft.kind.peek()));
    if !KINDS.iter().any(|(v, _)| *v == own) {
        let words = if own.is_empty() {
            t("kho.not_yet").to_owned()
        } else {
            own.clone()
        };
        kinds.insert(0, (own, words));
    }
    rsx! {
        Field { id: "kho-ten", label: t("kho.c_name"), value: draft.name, wrong, fixed, on_enter: save }
        Field { id: "kho-mac", label: t("kho.c_grade"), value: draft.grade, wrong, hint: t("kho.grade_hint"), on_enter: save }
        if sheet {
            Field { id: "kho-loai", label: t("kho.c_kind"), value: shown, wrong, fixed: true, on_enter: save }
        } else {
            Choice { id: "kho-loai", label: t("kho.c_kind"), value: draft.kind, options: kinds }
        }
        Field { id: "kho-day", label: t("kho.thick"), value: draft.thick, wrong, hint: "1.5 2 3", decimal: true, fixed: sheet, on_enter: save }
        Field { id: "kho-ho", label: t("kho.c_family"), value: draft.family, wrong, on_enter: save }
        Field { id: "kho-bm", label: t("kho.c_surface"), value: draft.surface, wrong, on_enter: save }
        Field { id: "kho-cat", label: t("kho.c_cut"), value: draft.cut, wrong, on_enter: save }
        if sheet {
            p { class: NOTE, {t("kho.sheet_edit")} }
        }
    }
}

#[component]
pub(crate) fn WordPanel(
    word: Word,
    kho: Kho,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Act>,
    close: Callback<()>,
) -> Element {
    let mut kind = use_signal(|| "bi-danh");
    let mut right = use_signal(String::new);
    let mut wrong: Signal<Wrong> = use_signal(|| None);
    let draft = use_draft(Material {
        ten: word.cach_viet.clone(),
        mac: Some(grade(&word.cach_viet)),
        loai: Some("SS".into()),
        ..Material::default()
    });
    let proof = use_proof("kho-bc", "vat_lieu");
    let known = kho.material(&right.read()).map(|m| m.ten.clone());
    let after = match (kind(), &known) {
        ("moi", _) => format!("{} {} {}", t("kho.after"), word.so_tam, t("kho.after_new")),
        (_, Some(m)) => format!(
            "{} {} {} «{m}». {}",
            t("kho.after"),
            word.so_tam,
            t("kho.after_to"),
            t("kho.after_raw")
        ),
        _ => t("kho.after_pick").to_owned(),
    };
    let save = {
        let (word, kho) = (word.cach_viet.clone(), kho.clone());
        use_callback(move |()| {
            if kind() == "moi" {
                if let Some(mut v) = draft.read(&kho, true, wrong) {
                    v["hanh_dong"] = "muc-moi".into();
                    v["cach_viet"] = word.as_str().into();
                    if proof.put(&mut v) {
                        act.call(("tu-vung", v, None));
                    }
                }
                return;
            }
            match kho.material(&right.peek()) {
                Some(m) => {
                    let mut v = json!({ "hanh_dong": "bi-danh", "cach_viet": word, "la": m.ten, "chu_sai": kind() == "sai" });
                    if proof.put(&mut v) {
                        act.call(("tu-vung", v, None));
                    }
                }
                None if right.peek().trim().is_empty() => {
                    say(wrong, "kho-dung", t("kho.need_right"))
                }
                None => say(wrong, "kho-dung", t("kho.no_right")),
            }
        })
    };
    rsx! {
        Panel {
            title: word.cach_viet.clone(),
            refused: proof.left(refused.clone()),
            close,
            foot: rsx! { Foot { words: t("kho.save"), disabled, close, save } },
            p { class: NOTE, "{word.so_tam} " {t("kho.word_used")} " " {word.don_vi_du.join(", ")} }
            fieldset { class: "min-w-0",
                legend { class: LABEL, {t("kho.word_what")} }
                for (value, key) in [("bi-danh", "kho.word_alias"), ("sai", "kho.word_typo"), ("moi", "kho.word_new")] {
                    label { key: "{value}", class: "flex cursor-pointer items-start gap-2 py-1.5",
                        input { class: "mt-1", "data-o": "true", r#type: "radio", name: "kho-la", value, checked: kind() == value, onchange: move |_| kind.set(value) }
                        span { {t(key)} }
                    }
                }
            }
            if kind() == "moi" {
                MaterialFields { draft, wrong, fixed: false, save }
            } else {
                div { class: "flex min-w-0 flex-col gap-1", "data-role": "kho-gan-giong",
                    h3 { class: LABEL, {t("kho.close_names")} }
                    if word.goi_y.is_empty() {
                        p { class: NOTE, {t("kho.close_none")} }
                    }
                    ul {
                        for g in word.goi_y.iter().cloned() {
                            li { key: "{g.ten}", class: "flex items-center gap-2 border-t border-[var(--border-c)] py-1.5 first:border-t-0",
                                div { class: "min-w-0 break-words",
                                    {g.ten.clone()}
                                    p { class: NOTE, {g.ly_do} }
                                }
                                button {
                                    class: format!("ml-auto {SMALL} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                                    r#type: "button",
                                    "aria-pressed": (known.as_ref() == Some(&g.ten)).to_string(),
                                    "aria-label": "{t(\"kho.pick\")} {g.ten}",
                                    // Fills the box only: the person still presses Lưu.
                                    onclick: move |_| {
                                        right.set(g.ten.clone());
                                        wrong.set(None);
                                    },
                                    {t(if known.as_ref() == Some(&g.ten) { "kho.picked" } else { "kho.pick" })}
                                }
                            }
                        }
                    }
                }
                Field { id: "kho-dung", label: t("kho.right"), value: right, wrong, hint: t("kho.type_to_find"), list: MATERIALS, on_enter: save }
            }
            ProofBox { proof, refused, on_enter: save }
            p { class: CARD, role: "status", {after} }
        }
    }
}

#[component]
fn MaterialPanel(
    /// `None` adds one.
    material: Option<Material>,
    kho: Kho,
    #[props(default)] live: Option<(u32, EventHandler<Run>)>,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Act>,
    close: Callback<()>,
) -> Element {
    let new = material.is_none();
    let this = material.unwrap_or_else(|| Material {
        loai: Some("SS".into()),
        ..Material::default()
    });
    let wrong: Signal<Wrong> = use_signal(|| None);
    let mut alias = use_signal(String::new);
    // Emptied once the spelling is in the list: a refusal leaves what was typed.
    let known = this.bi_danh.len();
    use_effect(use_reactive!(|known| {
        let _ = known;
        alias.set(String::new());
    }));
    let draft = use_draft(this.clone());
    let proof = use_proof("kho-bc", "vat_lieu");
    let ask = use_ask();
    let stay = Some(Open::Entry(this.ten.clone()));
    let save = {
        let (kho, old) = (kho.clone(), this.clone());
        use_callback(move |()| {
            ask.nothing(false);
            let Some(mut v) = draft.read(&kho, new, wrong) else {
                return;
            };
            v["hanh_dong"] = if new { "muc-moi" } else { "sua" }.into();
            let list = draft.differences(&old);
            if !new && proof.on && list.is_empty() {
                return ask.nothing(true);
            }
            if !proof.put(&mut v) {
                return;
            }
            if !new && proof.on {
                ask.edit(list, ("tu-vung", v, None));
            } else {
                act.call(("tu-vung", v, None));
            }
        })
    };
    let (off, whole) = (kho.bang_tat, kho.clone());
    let add = {
        let (stay, name) = (stay.clone(), this.ten.clone());
        use_callback(move |()| {
            let v = alias.peek().trim().to_owned();
            if v.is_empty() {
                return say(wrong, "kho-khac", t("kho.need_alias"));
            }
            if let Some(m) = kho.material(&v) {
                return say(wrong, "kho-khac", format!("{} {}", t("kho.belongs"), m.ten));
            }
            let mut v = json!({ "hanh_dong": "bi-danh", "cach_viet": v, "la": name });
            if proof.put(&mut v) {
                act.call(("tu-vung", v, stay.clone()));
            }
        })
    };
    let words = t(if new { "kho.material_add" } else { "kho.save" });
    rsx! {
        Panel {
            title: if new { t("kho.material_add").to_owned() } else { this.ten.clone() },
            refused: proof.left(refused.clone()),
            close,
            foot: rsx! { Foot { words, disabled, close, save } },
            IdButton { ma: this.ma_id.clone().unwrap_or_default() }
            MaterialFields { draft, wrong, fixed: !new, sheet: this.from_sheet() && !off, save }
            if let Some((rev, run)) = live.filter(|_| !new) {
                BendNumbers { material: this.ten.clone(), thick: this.do_day.clone().unwrap_or_default(), kho: whole.clone(), rev, disabled, run }
            }
            if !new {
                div { class: "flex min-w-0 flex-col gap-1",
                    h3 { class: LABEL, {t("kho.c_alias")} }
                    Names {
                        names: this.bi_danh.clone(),
                        none: t("kho.not_yet"),
                        button: t("kho.remove"),
                        disabled,
                        on_press: move |v: String| act.call(("tu-vung", json!({ "hanh_dong": "bo-bi-danh", "cach_viet": v }), stay.clone())),
                    }
                    div { class: "flex items-end gap-2",
                        div { class: "min-w-0 flex-1",
                            Field { id: "kho-khac", label: t("kho.alias_add"), value: alias, wrong, on_enter: add }
                        }
                        button { class: BTN, r#type: "button", disabled, onclick: move |_| add.call(()), {t("kho.add")} }
                    }
                }
            }
            ProofBox { proof, refused, on_enter: save }
            AskBox { ask, disabled, act }
        }
    }
}

/// Short names, each with one button.
#[component]
fn Names(
    names: Vec<String>,
    none: &'static str,
    button: &'static str,
    disabled: bool,
    on_press: EventHandler<String>,
) -> Element {
    rsx! {
        ul {
            if names.is_empty() {
                li { class: "py-1.5 text-[var(--text-muted)]", {none} }
            }
            for name in names {
                li { key: "{name}", class: "flex items-center gap-2 border-t border-[var(--border-c)] py-1.5 first:border-t-0",
                    span { class: "min-w-0 break-words", {name.clone()} }
                    button {
                        class: format!("ml-auto {SMALL}"),
                        r#type: "button",
                        "aria-label": "{button} {name}",
                        disabled,
                        onclick: move |_| on_press.call(name.clone()),
                        {button}
                    }
                }
            }
        }
    }
}

#[component]
fn CompanyNew(
    kho: Kho,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Act>,
    close: Callback<()>,
) -> Element {
    let name = use_signal(String::new);
    let reading = use_signal(String::new);
    let up = use_signal(String::new);
    let proof = use_proof("kho-bc", "khach");
    let wrong: Signal<Wrong> = use_signal(|| None);
    let mut options = vec![(String::new(), t("kho.is_level_1").to_owned())];
    options.extend((kho.cong_ty.iter().filter(|c| c.cap_1.is_none())).map(|c| {
        (
            c.ten.clone(),
            format!("{} {}", t("kho.level_2_of"), full_name(c)),
        )
    }));
    let save = use_callback(move |()| {
        let typed = |s: Signal<String>| Some(s.peek().trim().to_owned()).filter(|s| !s.is_empty());
        let (nhat, am) = (typed(name), typed(reading));
        let Some(ten) = nhat.clone().or_else(|| am.clone()) else {
            return say(wrong, "kho-cty", t("kho.need_company"));
        };
        let cap_1 = Some(up.peek().clone()).filter(|u| !u.is_empty());
        let this = Company {
            ten: ten.clone(),
            cap_1,
            ..Company::default()
        };
        let taken = (kho.cong_ty.iter()).any(|c| {
            c.cap_1 == this.cap_1
                && [&nhat, &am]
                    .into_iter()
                    .flatten()
                    .any(|n| c.is_called(n) || fold(&c.ten) == fold(n))
        });
        if taken {
            return say(wrong, "kho-cty", t("kho.company_exists"));
        }
        // Next the user writes its standards.
        let mut v = json!({ "hanh_dong": "them", "cong_ty": this.peer(&ten) });
        for (key, s) in [("nhat", nhat), ("am", am)] {
            if let Some(s) = s {
                v[key] = s.into();
            }
        }
        if proof.put(&mut v) {
            act.call(("cong-ty", v, Some(Open::Entry(this.id()))));
        }
    });
    rsx! {
        Panel {
            title: t("kho.company_add"),
            refused: proof.left(refused.clone()),
            close,
            foot: rsx! { Foot { words: t("kho.company_add"), disabled, close, save } },
            Field { id: "kho-cty", label: t("kho.company_name"), value: name, wrong, hint: t("kho.company_hint"), on_enter: save }
            Field { id: "kho-am", label: t("kho.company_reading"), value: reading, wrong, hint: t("kho.reading_hint"), on_enter: save }
            Choice { id: "kho-cha", label: t("kho.company_up"), value: up, options }
            ProofBox { proof, refused, on_enter: save }
            p { class: NOTE, {t("kho.company_next")} }
        }
    }
}

/// The boxes of a group: name, reading, shared part.
#[component]
fn GroupFields(
    name: Signal<String>,
    reading: Signal<String>,
    shared: Signal<String>,
    wrong: Signal<Wrong>,
    save: Callback<()>,
) -> Element {
    rsx! {
        Field { id: "kho-nhom-ten", label: t("kho.firm_name"), value: name, wrong, on_enter: save }
        Field { id: "kho-nhom-am", label: t("kho.firm_reading"), value: reading, wrong, hint: t("kho.reading_hint"), on_enter: save }
        Field { id: "kho-nhom-chung", label: t("kho.firm_shared"), value: shared, wrong, hint: t("kho.firm_shared_hint"), on_enter: save }
    }
}

/// The names typed for a group, as the plugin takes them; `None` without a name.
fn group_names(
    name: Signal<String>,
    reading: Signal<String>,
    shared: Signal<String>,
) -> Option<Value> {
    let of = |s: Signal<String>| s.peek().trim().to_owned();
    let (ten, chung) = (of(name), of(shared));
    if ten.is_empty() {
        return None;
    }
    let chung = if chung.is_empty() { &ten } else { &chung };
    Some(json!({ "ten": ten, "am": of(reading), "phan_chung": chung }))
}

#[component]
fn GroupNew(
    kho: Kho,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Act>,
    close: Callback<()>,
) -> Element {
    let name = use_signal(String::new);
    let reading = use_signal(String::new);
    let shared = use_signal(String::new);
    let proof = use_proof("kho-bc", "nhom_ct");
    let wrong: Signal<Wrong> = use_signal(|| None);
    let save = use_callback(move |()| {
        let Some(mut v) = group_names(name, reading, shared) else {
            return say(wrong, "kho-nhom-ten", t("kho.need_firm"));
        };
        v["hanh_dong"] = "tao-nhom".into();
        // The store numbers it the same way. Next the user adds its branches.
        let id = kho.nhom_ct.iter().map(|g| g.id).max().unwrap_or(0) + 1;
        let next = Group {
            id,
            ..Group::default()
        };
        if proof.put(&mut v) {
            act.call(("cong-ty", v, Some(Open::Entry(next.row()))));
        }
    });
    rsx! {
        Panel {
            title: t("kho.firm_add"),
            refused: proof.left(refused.clone()),
            close,
            foot: rsx! { Foot { words: t("kho.firm_add"), disabled, close, save } },
            GroupFields { name, reading, shared, wrong, save }
            ProofBox { proof, refused, on_enter: save }
            p { class: NOTE, {t("kho.firm_next")} }
        }
    }
}

#[component]
fn GroupPanel(
    this: Group,
    kho: Kho,
    refused: Option<String>,
    disabled: bool,
    display: Display,
    act: Callback<Act>,
    show: Callback<Open>,
    close: Callback<()>,
) -> Element {
    let mut add = use_signal(String::new);
    let size = this.thanh_vien.len();
    use_effect(use_reactive!(|size| {
        let _ = size;
        add.set(String::new());
    }));
    let wrong: Signal<Wrong> = use_signal(|| None);
    let proof = use_proof("kho-bc", "nhom_ct");
    let (id, row) = (this.id, this.row());
    let stay = Some(Open::Entry(row.clone()));
    let members: Vec<Company> = kho.members(&this).cloned().collect();
    let through: Vec<Company> = kho.through(&this).cloned().collect();
    let save = {
        let stay = stay.clone();
        use_callback(move |()| {
            // Any level 1 company: looked up as one of its peers.
            match kho.peer(&Company::default(), add.peek().trim()) {
                None => say(wrong, "kho-vao-nhom", t("kho.no_peer")),
                Some(c) if c.id_nhom.is_some() => say(wrong, "kho-vao-nhom", t("kho.branch_taken")),
                Some(c) => {
                    let mut v = json!({ "hanh_dong": "vao-nhom", "id_nhom": id, "cong_ty": company(&c.ten, None) });
                    if proof.put(&mut v) {
                        act.call(("cong-ty", v, stay.clone()));
                    }
                }
            }
        })
    };
    let orders = match this.chua_ro {
        0 => format!("{}, {} {}", t("kho.firm"), this.so_don, t("kho.orders")),
        n => format!(
            "{}, {} {}, {n} {}",
            t("kho.firm"),
            this.so_don,
            t("kho.orders"),
            t("kho.firm_unknown")
        ),
    };
    rsx! {
        Panel {
            title: this.ten.clone(),
            wide: true,
            refused: proof.left(refused.clone()),
            close,
            foot: rsx! { Foot { words: t("kho.branch_add"), disabled, close, save } },
            p { class: NOTE, {orders} }
            IdButton { ma: this.ma_id.clone().unwrap_or_default() }
            Rules { title: t("kho.firm_rules"), none: t("kho.firm_no_rules"), rules: this.quy_chuan.clone(), id: row.clone(), disabled, display, act, show }
            for (title, list, own) in [(t("kho.branch"), members, true), (t("kho.through"), through, false)] {
                if own || !list.is_empty() {
                    div { key: "{title}", class: "flex flex-col gap-1", "data-role": if own { "kho-chi-nhanh" } else { "kho-dat-qua" },
                        h3 { class: LABEL, {title} " ({list.len()})" }
                        ul {
                            if list.is_empty() {
                                li { class: "py-1.5 text-[var(--text-muted)]", {t("kho.branch_none")} }
                            }
                            for c in list {
                                li { key: "{c.id()}", class: "flex items-center gap-2 border-t border-[var(--border-c)] py-1.5 first:border-t-0",
                                    div { class: "min-w-0 flex-1 break-words",
                                        {full_name(&c)}
                                        p { class: NOTE, "{c.so_don} " {t("kho.orders")} ", {c.quy_chuan.len()} " {t("kho.rules")} }
                                    }
                                    button {
                                        class: SMALL,
                                        r#type: "button",
                                        "aria-label": "{t(\"kho.open\")} {c.shown()}",
                                        onclick: {
                                            let id = c.id();
                                            move |_| show.call(Open::Entry(id.clone()))
                                        },
                                        {t("kho.open")}
                                    }
                                    if own {
                                        button {
                                            class: SMALL,
                                            r#type: "button",
                                            "aria-label": "{t(\"kho.branch_drop\")} {c.shown()}",
                                            disabled,
                                            onclick: {
                                                let (ten, stay) = (c.ten.clone(), stay.clone());
                                                move |_| act.call(("cong-ty", json!({ "hanh_dong": "ra-nhom", "cong_ty": company(&ten, None) }), stay.clone()))
                                            },
                                            {t("kho.branch_drop")}
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Field { id: "kho-vao-nhom", label: t("kho.branch_add_label"), value: add, wrong, hint: t("kho.merge_hint"), list: COMPANIES, on_enter: save }
            // Boxes start again from the names when these change.
            for this in [this.clone()] {
                GroupNames { key: "{this.ten} {this.am:?} {this.phan_chung}", this, proof, disabled, act }
            }
            // One piece of evidence for the branch and for the names.
            ProofBox { proof, refused, on_enter: None }
            div { class: "flex items-center gap-2",
                p { class: NOTE, {t("kho.firm_drop_note")} }
                button { class: format!("ml-auto {SMALL}"), r#type: "button", "data-role": "kho-bo-nhom", disabled, onclick: move |_| act.call(("cong-ty", json!({ "hanh_dong": "bo-nhom", "id_nhom": id }), None)), {t("kho.firm_drop")} }
            }
        }
    }
}

#[component]
fn GroupNames(this: Group, proof: ProofForm, disabled: bool, act: Callback<Act>) -> Element {
    let ask = use_ask();
    let name = use_signal(|| this.ten.clone());
    let reading = use_signal(|| this.am.clone().unwrap_or_default());
    let shared = use_signal(|| this.phan_chung.clone());
    let wrong: Signal<Wrong> = use_signal(|| None);
    let save = use_callback(move |()| {
        let Some(mut v) = group_names(name, reading, shared) else {
            return say(wrong, "kho-nhom-ten", t("kho.need_firm"));
        };
        let list = changed(&[
            ("kho.firm_name", &this.ten, name),
            (
                "kho.firm_reading",
                this.am.as_deref().unwrap_or_default(),
                reading,
            ),
            ("kho.firm_shared", &this.phan_chung, shared),
        ]);
        v["hanh_dong"] = "sua-nhom".into();
        v["id_nhom"] = this.id.into();
        send_edit((ask, proof, act), list, v, Open::Entry(this.row()));
    });
    rsx! {
        section { class: "flex flex-col gap-2", "data-role": "kho-ten-nhom",
            GroupFields { name, reading, shared, wrong, save }
            AskBox { ask, disabled, act }
            button { class: format!("self-end {SMALL}"), r#type: "button", disabled, onclick: move |_| save.call(()), {t("kho.firm_save")} }
        }
    }
}

/// The boxes that differ from what they started with.
fn changed(boxes: &[(&'static str, &str, Signal<String>)]) -> Vec<Diff> {
    (boxes.iter())
        .map(|(key, old, now)| (*key, old.trim(), now.peek().trim().to_owned()))
        .filter(|(_, old, now)| old != now)
        .map(|(key, old, now)| (t(key).to_owned(), old.to_owned(), now))
        .collect()
}

/// Sends an edit of a company or a standard: with evidence and after a look at the old and new values
/// when the store keeps them, else at once.
fn send_edit(
    (ask, proof, act): (crate::plugin_kho_bc::Ask, ProofForm, Callback<Act>),
    list: Vec<Diff>,
    mut v: Value,
    then: Open,
) {
    ask.nothing(proof.on && list.is_empty());
    if (proof.on && list.is_empty()) || !proof.put(&mut v) {
        return;
    }
    let what = ("cong-ty", v, Some(then));
    if proof.on {
        ask.edit(list, what);
    } else {
        act.call(what);
    }
}

/// `2026-12-01` in the date order of the app.
fn day(s: &str, display: &Display) -> String {
    let ms = ahw_core::plugin_kho::Change {
        luc: format!("{s}T00:00:00Z"),
        ..Default::default()
    }
    .at_ms();
    // A day has no time zone.
    let plain = Display {
        offset_min: 0,
        ..*display
    };
    ms.map_or_else(|| s.to_owned(), |ms| fmt_date(ms, &plain))
}

#[component]
fn CompanyPanel(
    this: Company,
    kho: Kho,
    refused: Option<String>,
    disabled: bool,
    display: Display,
    act: Callback<Act>,
    show: Callback<Open>,
    close: Callback<()>,
) -> Element {
    let mut merge = use_signal(String::new);
    let merged = this.gop.len();
    use_effect(use_reactive!(|merged| {
        let _ = merged;
        merge.set(String::new());
    }));
    let wrong: Signal<Wrong> = use_signal(|| None);
    let proof = use_proof("kho-bc", "khach");
    let id = this.id();
    let stay = Some(Open::Entry(id.clone()));
    let group = kho.group_of(&this).cloned();
    // In a group the branch depends on the order: only what all of them share is shown.
    let up = kho.above(&this).filter(|_| group.is_none()).cloned();
    let under: Vec<Company> = kho.under(&this).cloned().collect();
    let save = {
        let (this, stay) = (this.clone(), stay.clone());
        use_callback(move |()| {
            let typed = merge.peek().trim().to_owned();
            match kho.peer(&this, &typed) {
                None => say(wrong, "kho-gop", t("kho.no_peer")),
                Some(c) if c.ten == this.ten => say(wrong, "kho-gop", t("kho.same_company")),
                Some(c) => {
                    let v = json!({ "hanh_dong": "gop", "tu": this.peer(&c.ten), "vao": this.peer(&this.ten) });
                    act.call(("cong-ty", v, stay.clone()));
                }
            }
        })
    };
    let (peer, back) = (this.clone(), stay.clone());
    rsx! {
        Panel {
            title: this.shown().to_owned(),
            wide: true,
            refused: proof.left(refused.clone()),
            close,
            foot: rsx! { Foot { words: t("kho.merge"), disabled, close, save } },
            IdButton { ma: this.ma_id.clone().unwrap_or_default() }
            p { class: NOTE,
                match (&this.cap_1, &group) {
                    (Some(_), Some(g)) => format!("{} {} ({}), {} {}", t("kho.through"), g.ten, this.qua.join(", "), this.so_don, t("kho.orders")),
                    (None, Some(g)) => format!("{} {}, {} {}", t("kho.branch_of"), g.ten, this.so_don, t("kho.orders")),
                    (Some(c), None) => format!("{} {c}, {} {}", t("kho.level_2_of"), this.so_don, t("kho.orders")),
                    (None, None) => format!("{}, {} {}", t("kho.level_1"), this.so_don, t("kho.orders")),
                }
            }
            // Boxes start again from the names when these change.
            for this in [this.clone()] {
                TwoNames { key: "{this.nhat:?} {this.am:?}", this, proof, refused: refused.clone(), disabled, act }
            }
            if let Some(g) = group.clone() {
                section { "data-role": "kho-chung",
                    div { class: "mb-1 flex items-center justify-between gap-2",
                        h3 { class: "font-semibold", {t("kho.firm_rules")} }
                        div { class: "flex shrink-0 gap-1.5",
                            button {
                                class: SMALL,
                                r#type: "button",
                                onclick: {
                                    let row = g.row();
                                    move |_| show.call(Open::Entry(row.clone()))
                                },
                                {t("kho.firm_open")}
                            }
                            if this.cap_1.is_none() {
                                button {
                                    class: SMALL,
                                    r#type: "button",
                                    "data-role": "kho-ra-nhom",
                                    disabled,
                                    onclick: {
                                        let (this, stay) = (this.clone(), stay.clone());
                                        move |_| act.call(("cong-ty", json!({ "hanh_dong": "ra-nhom", "cong_ty": company(&this.ten, None) }), stay.clone()))
                                    },
                                    {t("kho.branch_leave")}
                                }
                            }
                        }
                    }
                    if g.quy_chuan.is_empty() {
                        p { class: NOTE, {t("kho.firm_no_rules")} }
                    }
                    for q in g.quy_chuan.iter().cloned() {
                        RuleCard { key: "{q.id}", note: format!("{} {}, {}", t("kho.firm"), g.ten, q.can_cu), rule: q }
                    }
                }
            }
            Rules { title: t("kho.own_rules"), none: t("kho.no_rules"), rules: this.quy_chuan.clone(), id: id.clone(), disabled, display, act, show }
            if let Some(up) = up.filter(|u| !u.quy_chuan.is_empty()) {
                section { "data-role": "kho-cap-1",
                    h3 { class: "font-semibold", {t("kho.from_level_1")} }
                    p { class: "mb-1 text-xs text-[var(--text-muted)]", {t("kho.level_2_wins")} }
                    for q in up.quy_chuan {
                        RuleCard { key: "{q.id}", note: format!("{}, {}", t("kho.by_level_1"), q.can_cu), rule: q }
                    }
                }
            }
            if this.cap_1.is_none() {
                div { class: "flex flex-col gap-1",
                    h3 { class: LABEL, {t("kho.level_2_list")} }
                    ul {
                        if under.is_empty() {
                            li { class: "py-1.5 text-[var(--text-muted)]", {t("kho.not_yet")} }
                        }
                        for c in under {
                            li { key: "{c.ten}", class: "flex items-center gap-2 border-t border-[var(--border-c)] py-1.5 first:border-t-0",
                                span { class: "min-w-0 break-words", {full_name(&c)} }
                                span { class: NOTE, "{c.quy_chuan.len()} " {t("kho.rules")} }
                                button { class: format!("ml-auto {SMALL}"), r#type: "button", "aria-label": "{t(\"kho.open\")} {c.ten}", onclick: move |_| show.call(Open::Entry(c.id())), {t("kho.open")} }
                            }
                        }
                    }
                }
            }
            div { class: "flex flex-col gap-1",
                h3 { class: LABEL, {t("kho.c_merged")} }
                Names {
                    names: this.gop.clone(),
                    none: t("kho.none_merged"),
                    button: t("kho.split"),
                    disabled,
                    on_press: move |g: String| act.call(("cong-ty", json!({ "hanh_dong": "tach", "cong_ty": peer.peer(&g) }), back.clone())),
                }
            }
            Field { id: "kho-gop", label: t("kho.merge_label"), value: merge, wrong, hint: t("kho.merge_hint"), list: COMPANIES, on_enter: save }
            p { class: NOTE, {t("kho.merge_note")} }
        }
    }
}

/// The Japanese name and the reading of a company. A suggested reading waits in the box: only the
/// button keeps it.
#[component]
fn TwoNames(
    this: Company,
    /// The evidence of the panel it stands in, and why the store refused.
    proof: Option<ProofForm>,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Act>,
) -> Element {
    let ask = use_ask();
    let own = use_proof("kho-bc", "khach");
    let proof = proof.unwrap_or(own);
    let hint = this.am_goi_y.clone().filter(|_| this.am.is_none());
    let name = use_signal(|| this.nhat.clone().unwrap_or_default());
    let reading = use_signal(|| (this.am.clone().or(hint.clone())).unwrap_or_default());
    let wrong: Signal<Wrong> = use_signal(|| None);
    let suggested = hint.is_some() && hint.as_deref() == Some(reading.read().trim());
    let save = use_callback(move |()| {
        let (nhat, am) = (
            name.peek().trim().to_owned(),
            reading.peek().trim().to_owned(),
        );
        if nhat.is_empty() && am.is_empty() {
            return say(wrong, "kho-ten-nhat", t("kho.need_company"));
        }
        let v = json!({ "hanh_dong": "dat-ten", "cong_ty": this.peer(&this.ten), "nhat": nhat, "am": am });
        let old = |v: &Option<String>| v.clone().unwrap_or_default();
        let list = changed(&[
            ("kho.company_name", &old(&this.nhat), name),
            ("kho.company_reading", &old(&this.am), reading),
        ]);
        send_edit((ask, proof, act), list, v, Open::Entry(this.id()));
    });
    rsx! {
        section { class: "flex flex-col gap-2", "data-role": "kho-hai-ten",
            Field { id: "kho-ten-nhat", label: t("kho.company_name"), value: name, wrong, on_enter: save }
            Field { id: "kho-ten-am", label: t("kho.company_reading"), value: reading, wrong, on_enter: save }
            ProofBox { proof, refused, on_enter: save }
            AskBox { ask, disabled, act }
            div { class: "flex items-center gap-2",
                if suggested {
                    p { class: NOTE, role: "status", {t("kho.reading_suggested")} }
                }
                button { class: format!("ml-auto {SMALL}"), r#type: "button", "data-role": "kho-luu-ten", disabled, onclick: move |_| save.call(()), {t("kho.names_save")} }
            }
        }
    }
}

/// Standards of one company or group, with their buttons.
#[component]
fn Rules(
    title: &'static str,
    none: &'static str,
    rules: Vec<Rule>,
    /// The entry they belong to.
    id: String,
    disabled: bool,
    display: Display,
    act: Callback<Act>,
    show: Callback<Open>,
) -> Element {
    let new_rule = id.clone();
    rsx! {
        section { "data-role": "kho-quy-chuan",
            div { class: "mb-1 flex items-center justify-between gap-2",
                h3 { class: "font-semibold", {title} }
                button { class: SMALL, r#type: "button", "data-role": "kho-them-quy-chuan", onclick: move |_| show.call(Open::Rule(new_rule.clone(), None)), {t("kho.rule_add")} }
            }
            if rules.is_empty() {
                p { class: NOTE, {none} }
            }
            for q in rules {
                RuleCard { key: "{q.id}",
                    note: format!("{}, {} {}", q.can_cu, t("kho.rule_day"), day(&q.ngay, &display)),
                    rule: q.clone(),
                    div { class: "flex shrink-0 gap-1.5",
                        button {
                            class: SMALL,
                            r#type: "button",
                            "aria-label": "{t(\"kho.edit\")} {label_of(&GROUPS, &q.nhom)}",
                            onclick: {
                                let id = id.clone();
                                move |_| show.call(Open::Rule(id.clone(), Some(q.id)))
                            },
                            {t("kho.edit")}
                        }
                        button {
                            class: SMALL,
                            r#type: "button",
                            "aria-label": "{t(\"kho.remove\")} {label_of(&GROUPS, &q.nhom)}",
                            disabled,
                            onclick: {
                                let id = id.clone();
                                move |_| act.call(("cong-ty", json!({ "hanh_dong": "bo-quy-chuan", "id": q.id }), Some(Open::Entry(id.clone()))))
                            },
                            {t("kho.remove")}
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn RuleCard(rule: Rule, note: String, children: Element) -> Element {
    rsx! {
        article { class: "border-t border-[var(--border-c)] py-2.5",
            h4 { class: "mb-0.5 text-xs font-semibold text-[var(--text-muted)]", {label_of(&GROUPS, &rule.nhom)} }
            p { class: "whitespace-pre-wrap break-words", {rule.noi_dung} }
            div { class: "mt-1.5 flex items-center justify-between gap-1.5",
                span { class: "min-w-0 break-words text-xs text-[var(--text-muted)]", {note} }
                {children}
            }
        }
    }
}

/// Whose standards a panel writes. The scope is the `ten` of one branch, or empty for the whole group.
#[derive(Debug, Clone, PartialEq)]
struct Owner {
    name: String,
    /// What stands after the name.
    about: String,
    company: Value,
    rules: Vec<Rule>,
    group: Option<i64>,
    /// Scopes to choose from; none outside a group.
    scopes: Vec<(String, String)>,
    /// Scope of the standards it has.
    scope: String,
}

impl Owner {
    fn of_company(c: &Company, k: &Kho) -> Self {
        let group = k.group_of(c).filter(|_| c.cap_1.is_none());
        Owner {
            name: c.ten.clone(),
            about: match (&c.cap_1, group) {
                (Some(up), _) => format!(
                    " ({} {up}), {}",
                    t("kho.level_2_of").to_lowercase(),
                    t("kho.rule_for_2")
                ),
                (None, Some(g)) => format!(" ({} {})", t("kho.branch_of").to_lowercase(), g.ten),
                (None, None) => format!(
                    " ({}), {}",
                    t("kho.level_1").to_lowercase(),
                    t("kho.rule_for_1")
                ),
            },
            company: company(&c.ten, c.cap_1.as_deref()),
            rules: c.quy_chuan.clone(),
            group: group.map(|g| g.id),
            scopes: (group.into_iter())
                .flat_map(|_| {
                    [
                        (String::new(), t("kho.scope_all").to_owned()),
                        (c.ten.clone(), t("kho.scope_this").to_owned()),
                    ]
                })
                .collect(),
            scope: c.ten.clone(),
        }
    }

    fn of_group(g: &Group, k: &Kho) -> Self {
        let one = |c: &Company| {
            let words = format!("{} {}", t("kho.scope_one"), c.shown());
            (c.ten.clone(), words)
        };
        let all = (String::new(), t("kho.scope_all").to_owned());
        Owner {
            name: g.ten.clone(),
            about: format!(" ({})", t("kho.firm").to_lowercase()),
            company: Value::Null,
            rules: g.quy_chuan.clone(),
            group: Some(g.id),
            scopes: [all].into_iter().chain(k.members(g).map(one)).collect(),
            scope: String::new(),
        }
    }

    /// Adds to `v` whose the standard `rule` is, or will be when it moves to `scope`.
    fn aim(&self, v: &mut Value, rule: Option<i64>, scope: &str) {
        let whole = self.group.filter(|_| scope.is_empty());
        let one = || match self.company.is_null() {
            true => company(scope, None),
            false => self.company.clone(),
        };
        match (rule, whole) {
            (Some(_), _) if self.group.is_none() || scope == self.scope => {}
            (Some(_), Some(_)) => v["ca_nhom"] = true.into(),
            (None, Some(id)) => v["id_nhom"] = id.into(),
            (_, None) => {
                v["cong_ty"] = one();
                if self.group.is_some() {
                    v["ca_nhom"] = false.into();
                }
            }
        }
    }
}

#[component]
fn RulePanel(
    owner: Owner,
    /// The entry to show after it.
    back: String,
    /// `None` adds one.
    rule: Option<i64>,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Act>,
    close: Callback<()>,
) -> Element {
    let old = (owner.rules.iter().find(|q| Some(q.id) == rule)).cloned();
    let proof = use_proof("kho-bc", "quy_chuan");
    let ask = use_ask();
    let was = old.clone().unwrap_or_default();
    let start = old.unwrap_or_else(|| Rule {
        nhom: "ten".into(),
        ..Rule::default()
    });
    let group = use_signal(|| start.nhom);
    let text = use_signal(|| start.noi_dung);
    let reason = use_signal(|| start.can_cu);
    // A new standard is for the whole group unless the person says otherwise.
    let scope = use_signal(|| match rule {
        Some(_) => owner.scope.clone(),
        None => String::new(),
    });
    let wrong: Signal<Wrong> = use_signal(|| None);
    let save = {
        let owner = owner.clone();
        use_callback(move |()| {
            let (nd, cc) = (
                text.peek().trim().to_owned(),
                reason.peek().trim().to_owned(),
            );
            if nd.is_empty() {
                return say(wrong, "kho-nd", t("kho.need_rule"));
            }
            if cc.is_empty() {
                return say(wrong, "kho-can", t("kho.need_reason"));
            }
            let mut v = json!({ "nhom": group.peek().clone(), "noi_dung": nd, "can_cu": cc });
            match rule {
                Some(id) => {
                    v["hanh_dong"] = "sua-quy-chuan".into();
                    v["id"] = id.into();
                }
                None => {
                    v["hanh_dong"] = "them-quy-chuan".into();
                }
            }
            owner.aim(&mut v, rule, &scope.peek());
            let then = Open::Entry(back.clone());
            if rule.is_none() {
                if proof.put(&mut v) {
                    act.call(("cong-ty", v, Some(then)));
                }
                return;
            }
            let of_group = |g: &str| label_of(&GROUPS, g);
            let of_scope = |s: &str| {
                let found = owner.scopes.iter().find(|o| o.0 == s);
                found.map(|o| o.1.clone()).unwrap_or_default()
            };
            let mut list = changed(&[
                ("kho.rule_text", &was.noi_dung, text),
                ("kho.reason", &was.can_cu, reason),
            ]);
            for (key, old, now) in [
                ("kho.group", of_group(&was.nhom), of_group(&group.peek())),
                ("kho.scope", of_scope(&owner.scope), of_scope(&scope.peek())),
            ] {
                if old != now {
                    list.push((t(key).to_owned(), old, now));
                }
            }
            send_edit((ask, proof, act), list, v, then);
        })
    };
    rsx! {
        Panel {
            title: t(if rule.is_some() { "kho.rule_edit" } else { "kho.rule_add" }),
            wide: true,
            refused: proof.left(refused.clone()),
            close,
            foot: rsx! {
                button { class: BTN, r#type: "button", onclick: move |_| close.call(()), {t("kho.back")} }
                button { class: MAIN, r#type: "button", "data-role": "kho-luu", disabled, onclick: move |_| save.call(()), {t("kho.rule_save")} }
            },
            p { class: CARD,
                {t("kho.rule_for")} " "
                b { {owner.name.clone()} }
                {owner.about.clone()}
            }
            if !owner.scopes.is_empty() {
                Choice { id: "kho-pham-vi", label: t("kho.scope"), value: scope, options: owner.scopes.clone() }
            }
            Choice { id: "kho-nhom", label: t("kho.group"), value: group, options: choices(&GROUPS) }
            Field { id: "kho-nd", label: t("kho.rule_text"), value: text, wrong, hint: t("kho.rule_hint"), tall: true }
            Field { id: "kho-can", label: t("kho.reason"), value: reason, wrong, hint: t("kho.reason_hint"), on_enter: save }
            ProofBox { proof, refused, on_enter: save }
            AskBox { ask, disabled, act }
        }
    }
}

#[component]
fn RelationNew(
    kho: Kho,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Act>,
    close: Callback<()>,
) -> Element {
    let order = use_signal(String::new);
    let origin = use_signal(String::new);
    let kind = use_signal(|| "lap_lai".to_owned());
    let proof = use_proof("kho-bc", "quan_he");
    let wrong: Signal<Wrong> = use_signal(|| None);
    let save = use_callback(move |()| {
        let (ma, goc) = (
            order.peek().trim().to_owned(),
            origin.peek().trim().to_owned(),
        );
        if ma.is_empty() {
            return say(wrong, "kho-don", t("kho.need_order"));
        }
        if goc.is_empty() {
            return say(wrong, "kho-goc", t("kho.need_origin"));
        }
        if goc == ma {
            return say(wrong, "kho-goc", t("kho.same_order"));
        }
        if (kho.quan_he.iter()).any(|r| r.ma == ma && r.ma_goc == goc && r.ten_tam.is_empty()) {
            return say(wrong, "kho-goc", t("kho.relation_exists"));
        }
        let mut v = json!({ "hanh_dong": "xac-nhan", "ma": ma, "ma_goc": goc, "loai": kind.peek().clone() });
        if proof.put(&mut v) {
            act.call(("quan-he", v, None));
        }
    });
    rsx! {
        Panel {
            title: t("kho.relation_add"),
            refused: proof.left(refused.clone()),
            close,
            foot: rsx! { Foot { words: t("kho.relation_add"), disabled, close, save } },
            Field { id: "kho-don", label: t("kho.new_order"), value: order, wrong, hint: t("kho.order_hint"), on_enter: save }
            Field { id: "kho-goc", label: t("kho.c_origin"), value: origin, wrong, hint: t("kho.origin_hint"), on_enter: save }
            Choice { id: "kho-kieu", label: t("kho.c_type"), value: kind, options: choices(&RELS) }
            ProofBox { proof, refused, on_enter: save }
            p { class: NOTE, {t("kho.relation_note")} }
        }
    }
}

/// The note of the order does not name the original: a person's word needs evidence.
fn needs_evidence(r: &Relation) -> bool {
    !r.chu_y.as_ref().is_some_and(|c| c.contains(&r.ma_goc))
}

#[component]
fn RelationPanel(
    this: Relation,
    refused: Option<String>,
    disabled: bool,
    act: Callback<Act>,
    close: Callback<()>,
) -> Element {
    let kind = use_signal(|| this.loai.clone());
    let (tone, words) = state_of(&this);
    // The store reads the note its own way: when it wants evidence all the same, the boxes come.
    let wanted = (refused.as_ref()).is_some_and(|r| r.to_lowercase().contains("bằng chứng"));
    let mut proof = use_proof("kho-bc", "quan_he");
    proof.on = proof.on && (needs_evidence(&this) || wanted);
    let decide = {
        let this = this.clone();
        use_callback(move |what: &'static str| {
            let mut v = json!({
                "hanh_dong": what, "id_don": this.id_don, "ma_goc": this.ma_goc, "ten_tam": this.ten_tam,
                "ten_tam_goc": this.ten_tam_goc, "loai": kind.peek().clone(),
            });
            if what == "bac" || proof.put(&mut v) {
                act.call(("quan-he", v, None));
            }
        })
    };
    rsx! {
        Panel {
            title: format!(
                "{} {} {}",
                with_plate(&this.ma, &this.ten_tam),
                t("kho.from_order"),
                with_plate(&this.ma_goc, &this.ten_tam_goc),
            ),
            refused: proof.left(refused.clone()),
            close,
            foot: rsx! {
                button { class: BTN, r#type: "button", disabled: disabled || this.trang_thai == "da_bac", onclick: move |_| decide.call("bac"), {t("kho.reject")} }
                button { class: MAIN, r#type: "button", "data-role": "kho-luu", disabled: disabled || this.trang_thai == "da_xac_nhan", onclick: move |_| decide.call("xac-nhan"), {t("kho.confirm")} }
            },
            IdButton { ma: relation_id(&this) }
            p {
                span { class: format!("font-semibold {tone}"), {words} }
                if let Some(who) = this.may.as_ref().filter(|m| !m.is_empty()) {
                    span { class: NOTE, " " {t("kho.by")} " {who}" }
                }
            }
            p { class: CARD, {t("kho.c_note")} ": " {this.chu_y.clone().filter(|c| !c.is_empty()).unwrap_or_else(|| t("kho.by_hand").into())} }
            Choice { id: "kho-kieu", label: t("kho.c_type"), value: kind, options: choices(&RELS) }
            ProofBox { proof, refused, on_enter: None }
            if this.tinh_trang_goc == "chua_thay" {
                p { class: NOTE, {t("kho.origin_later")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use ahw_core::format::DateFormat;

    const UTC: Display = Display {
        offset_min: 0,
        date: DateFormat::Dmy,
    };

    /// Invented data: two level 1 customers, one level 2, two standards.
    fn kho() -> Kho {
        let rule = |id: i64, text: &str| json!({ "id": id, "nhom": "uon", "noi_dung": text, "can_cu": "đơn 900112", "ngay": "2026-12-01", "may": "may-01" });
        serde_json::from_value(json!({
            "ban": 12,
            "tu_la": [{ "cach_viet": "SUS304 No1", "so_tam": 41, "don_vi_du": ["900112"], "goi_y": [{ "ten": "SUS304 No.1", "ly_do": "Chỉ khác dấu hoặc khoảng trắng" }] }],
            "vat_lieu": [{ "ten": "SUS304 No.1", "mac": "SUS304", "loai": "SUS", "do_day": "3 4", "bi_danh": ["SUS304 No,1"], "so_tam": 9 }],
            "cong_ty": [
                { "ten": "Khách A", "gop": ["Khách A (株)"], "so_don": 3, "quy_chuan": [rule(1, "V lớn hơn")] },
                { "ten": "Cuối", "cap_1": "Khách A", "so_don": 1, "quy_chuan": [rule(2, "theo Job No")] },
                { "ten": "Khách B", "so_don": 0, "quy_chuan": [] }],
            "quan_he": [
                { "id_don": 7, "ma": "900208", "ma_goc": "900112", "loai": "lap_lai", "trang_thai": "may_doc", "tinh_trang_goc": "co", "chu_y": "リピート900112" },
                { "id_don": 8, "ma": "900163", "ma_goc": "880020", "loai": "tham_khao", "trang_thai": "may_doc", "tinh_trang_goc": "chua_thay" }],
            "tam": [{ "ma": "900112", "ten": "T-1", "vat_lieu": "SUS304 No,1", "vat_lieu_chuan": "SUS304 No.1", "do_day": 9.0, "so_luong": 2, "khach": "Khách A", "khach_2": "Cuối", "canh_bao": ["độ dày lạ"] }],
            "lich_su": [{ "ban": 12, "luc": "2026-12-22T09:14:00Z", "may": "may-01", "viec": "thêm công ty" }]
        }))
        .unwrap()
    }

    #[component]
    fn Whole(kho: Option<Kho>, lost: Option<String>) -> Element {
        rsx! { KhoScreen { title: "Kho tri thức", kho, lost, run: |_| {}, on_retry: |()| {}, disabled: false } }
    }

    #[component]
    fn One(tab: Tab, what: Open, refused: Option<String>) -> Element {
        let act = use_callback(|_: Act| {});
        let show = use_callback(|_: Open| {});
        let close = use_callback(|()| {});
        rsx! { Side { kho: kho(), tab, what, refused, disabled: false, display: UTC, act, show, close } }
    }

    fn whole(kho: Option<Kho>, lost: Option<&str>) -> String {
        let lost = lost.map(str::to_owned);
        let mut dom = VirtualDom::new_with_props(Whole, WholeProps { kho, lost });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn side(tab: Tab, what: Open, refused: Option<&str>) -> String {
        let refused = refused.map(str::to_owned);
        let mut dom = VirtualDom::new_with_props(One, OneProps { tab, what, refused });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    fn names(tab: Tab, find: &str) -> Vec<String> {
        (lines(&kho(), tab, find, &UTC).into_iter())
            .filter_map(|l| l.open)
            .collect()
    }

    #[component]
    fn Line(sheet: Option<Sheet>) -> Element {
        let act = use_callback(|_: Act| {});
        rsx! { SheetLine { sheet, count: 27, disabled: false, display: UTC, act } }
    }

    fn line(sheet: Value) -> String {
        let sheet = serde_json::from_value(sheet).unwrap();
        let mut dom = VirtualDom::new_with_props(Line, LineProps { sheet });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// KT-D15: the line above the materials says where they come from and how the last read went.
    #[test]
    fn the_sheet_line_tells_its_state() {
        let link = "https://docs.google.com/spreadsheets/d/x/edit";
        // 2026-12-22 and 2026-12-23, 08:00 UTC.
        let (d22, d23) = (1_797_926_400, 1_798_012_800);
        let h = line(Value::Null);
        assert!(
            h.contains("Chưa đặt bảng nguồn") && !h.contains("button"),
            "{h}"
        );
        let h = line(json!({ "link": link, "luc": 0 }));
        assert!(h.contains("Chưa lấy được lần nào."), "{h}");
        let h = line(json!({ "link": link, "luc": d23, "luc_duoc": d23, "bo_qua": ["SS41"] }));
        let words = "Nguồn: bảng FNAME DATA · 27 vật liệu · lấy lúc 23/12/2026 08:00:00";
        assert!(h.contains(words) && h.contains("SS41"), "{h}");
        assert!(
            h.contains("kho-mo-bang") && h.contains("kho-cap-nhat"),
            "{h}"
        );
        assert!(!h.contains("kho-van-lay"), "{h}");
        assert_controls_named(&h);
        let h = line(json!({ "link": link, "luc": d23, "luc_duoc": d22, "loi": "không có mạng" }));
        let words = "Không lấy được bảng lúc 23/12/2026 08:00:00 (không có mạng). Đang dùng bản 22/12/2026 08:00:00.";
        assert!(h.contains(words), "{h}");
        let h = line(
            json!({ "link": link, "luc": d23, "loi": "bảng thiếu 14 trong 27 vật liệu", "mat": 14 }),
        );
        assert!(
            h.contains("kho-van-lay") && h.contains("đánh dấu mất 14 vật liệu"),
            "{h}"
        );
    }

    fn fields(sheet: bool) -> String {
        #[component]
        fn Fields(sheet: bool) -> Element {
            let draft = use_draft(kho().vat_lieu.remove(0));
            let wrong: Signal<Wrong> = use_signal(|| None);
            let save = use_callback(|()| {});
            rsx! { MaterialFields { draft, wrong, fixed: true, sheet, save } }
        }
        let mut dom = VirtualDom::new_with_props(Fields, FieldsProps { sheet });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// KT-D15: the kind and thicknesses of a material from the sheet are only shown.
    #[test]
    fn the_sheet_owns_kind_and_thicknesses() {
        let h = fields(true);
        assert!(!h.contains("<select") && h.contains("Inox (SUS)"), "{h}");
        assert_eq!(h.matches("readonly").count(), 3, "{h}");
        assert!(h.contains("sửa ở bảng FNAME DATA"), "{h}");
        let h = fields(false);
        assert!(h.contains("<select") && !h.contains("FNAME DATA"), "{h}");
        assert_eq!(h.matches("readonly").count(), 1, "{h}");
    }

    #[test]
    fn a_material_gone_from_the_sheet_is_marked() {
        let mut k = kho();
        let cell = |k: &Kho| lines(k, Tab::Materials, "", &UTC).remove(0).cells.remove(0);
        assert_eq!(cell(&k), Cell::Name("SUS304 No.1".into()));
        k.vat_lieu[0].nguon = "bang_cu".into();
        assert_eq!(cell(&k), Cell::Gone("SUS304 No.1".into()));
    }

    #[test]
    fn loading_empty_and_lost_are_three_screens() {
        let h = whole(None, None);
        assert!(
            h.contains("aria-busy=\"true\"") && !h.contains("role=\"alert\""),
            "{h}"
        );
        let h = whole(None, Some("https://may-chu.test"));
        assert!(
            h.contains(t("kho.lost")) && h.contains(t("plugintab.retry")),
            "{h}"
        );
        assert!(!h.contains("<table"), "{h}");
        let h = whole(Some(Kho::default()), None);
        assert!(h.contains(t("kho.materials_none_why")), "{h}");
        for tab in TABS {
            assert!(h.contains(tab.title()), "{h}");
        }
        assert_controls_named(&h);
    }

    /// 4.8: the search across the store and the quick check stand above every section.
    #[test]
    fn the_search_and_the_check_are_there_in_every_tab() {
        #[component]
        fn At(i: usize) -> Element {
            let run = |_| {};
            rsx! { KhoScreen { title: "Kho", kho: kho(), lost: None, run, on_retry: |()| {}, disabled: false, first: i } }
        }
        for (i, tab) in TABS.into_iter().enumerate() {
            let mut dom = VirtualDom::new_with_props(At, AtProps { i });
            dom.rebuild_in_place();
            let h = dioxus_ssr::render(&dom);
            let on = format!("id=\"{}\"", tab.id());
            let on = h[h.find(&on).unwrap()..].find("aria-selected=\"true\"");
            assert!(on.is_some_and(|n| n < 400), "{i} {h}");
            assert!(
                h.contains(t("kho.find_all")) && h.contains(t("kho.k_title")),
                "{i} {h}"
            );
            assert_controls_named(&h);
        }
        // Nothing to search in without the store.
        assert!(!whole(None, Some("https://may-chu.test")).contains("kho-tim-het"));
    }

    #[test]
    fn a_search_reads_the_standards_and_keeps_the_parent() {
        assert_eq!(
            names(Tab::Companies, ""),
            ["Khách A", "Khách A › Cuối", "Khách B"]
        );
        assert_eq!(
            names(Tab::Companies, "job no"),
            ["Khách A", "Khách A › Cuối"]
        );
        assert_eq!(names(Tab::Companies, "khách b"), ["Khách B"]);
        assert_eq!(names(Tab::Materials, "ＳＵＳ304 no,1"), ["SUS304 No.1"]);
        assert!(names(Tab::Relations, "123").is_empty());
    }

    #[test]
    fn only_relations_that_can_be_decided_are_counted() {
        assert_eq!(Tab::Relations.count(&kho()), Some((1, true)));
        let states: Vec<_> = kho().quan_he.iter().map(|r| state_of(r).1).collect();
        assert_eq!(states, [t("kho.st_wait"), t("kho.st_missing")]);
    }

    #[test]
    fn a_plate_shows_the_standard_name_and_the_text_of_the_csv() {
        let l = &lines(&kho(), Tab::Plates, "", &UTC)[0];
        let m = Cell::Material("SUS304 No.1".into(), Some("SUS304 No,1".into()));
        assert_eq!(l.cells[2], m);
        assert_eq!(l.cells[0], Cell::Text("900112".into()));
        let mut old = kho();
        old.tam.as_mut().unwrap()[0].tung_loi = true;
        let l = &lines(&old, Tab::Plates, "", &UTC)[0];
        assert_eq!(l.cells[0], Cell::Faulty("900112".into()));
        assert_eq!(l.cells[3], Cell::Text("9".into()));
        assert_eq!(l.cells[5], Cell::Text("Khách A › Cuối".into()));
        let h = &lines(&kho(), Tab::History, "", &UTC)[0];
        assert_eq!(h.cells[1], Cell::Text("22/12/2026 09:14:00".into()));
        assert_eq!(h.cells[3], Cell::Text("Thêm công ty".into()));
    }

    #[test]
    fn kn_34_every_panel_that_writes_something_new_asks_for_evidence() {
        #[component]
        fn Kept(tab: Tab, what: Open) -> Element {
            crate::plugin_kho_bc::tests::desk("An");
            rsx! { One { tab, what, refused: Some("Đơn 900112 không có tin «41».".to_owned()) } }
        }
        let by_hand = Relation {
            chu_y: None,
            ..kho().quan_he.remove(0)
        };
        let all = [
            (Tab::Words, Open::Entry("SUS304 No1".into()), true),
            (Tab::Materials, Open::New, true),
            (Tab::Materials, Open::Entry("SUS304 No.1".into()), true),
            (Tab::Companies, Open::New, true),
            (Tab::Companies, Open::NewGroup, true),
            (Tab::Companies, Open::Entry("Khách A".into()), true),
            (Tab::Companies, Open::Rule("Khách A".into(), Some(1)), true),
            (Tab::Relations, Open::New, true),
            // The note of the order names the original.
            (Tab::Relations, Open::Entry(kho().quan_he[0].id()), false),
        ];
        for (tab, what, asks) in all {
            let mut dom = VirtualDom::new_with_props(
                Kept,
                KeptProps {
                    tab,
                    what: what.clone(),
                },
            );
            dom.rebuild_in_place();
            let h = dioxus_ssr::render(&dom);
            assert_eq!(h.contains("kho-bc-tin"), asks, "{what:?} {h}");
            // The refusal is said once: at its box, or below when there is none.
            assert_eq!(h.matches("không có tin «41»").count(), 1, "{what:?} {h}");
            assert_controls_named(&h);
        }
        assert!(needs_evidence(&by_hand) && !needs_evidence(&kho().quan_he[0]));
    }

    #[test]
    fn a_history_line_has_the_five_columns_of_the_trace() {
        let heads: Vec<&str> = Tab::History.cols().iter().map(|c| t(c.key)).collect();
        for words in ["Ai làm", "Thay mặt ai", "Lượt chạy", "Theo luật", "Dựa vào"] {
            assert!(heads.contains(&words), "{words}: {heads:?}");
        }
        let line = &lines(&kho(), Tab::History, "", &UTC)[0];
        assert_eq!(line.cells.len(), heads.len());
        // A narrow list writes them below what was done.
        fn app() -> Element {
            let mut k = kho();
            k.lich_su[0].vet.ai_lam = Some("Người".into());
            let line = lines(&k, Tab::History, "", &UTC).remove(0);
            let on_toggle = use_callback(|_: String| {});
            rsx! { table { tbody { Row { line, classes: vec![String::new(); 9], picked: None, on_open: |_| {}, on_toggle } } } }
        }
        let mut dom = VirtualDom::new(app);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_eq!(h.matches("kho-dau-vet").count(), 1, "{h}");
        let below = h.find("Thêm công ty") < h.find("kho-dau-vet");
        assert!(
            below && h.contains("[@container(min-width:860px)]:hidden"),
            "{h}"
        );
    }

    #[test]
    fn a_level_2_customer_shows_its_own_standards_and_those_of_level_1() {
        let h = side(Tab::Companies, Open::Entry("Khách A › Cuối".into()), None);
        let (own, up) = (h.find("theo Job No").unwrap(), h.find("V lớn hơn").unwrap());
        assert!(own < up && h.contains(t("kho.level_2_wins")), "{h}");
        assert!(h.contains("01/12/2026"), "{h}");
        let h = side(Tab::Companies, Open::Entry("Khách A".into()), None);
        assert!(
            !h.contains("theo Job No") && h.contains(t("kho.level_2_list")),
            "{h}"
        );
        assert!(
            h.contains("Khách A (株)") && h.contains(t("kho.split")),
            "{h}"
        );
    }

    #[test]
    fn every_control_of_every_panel_is_named_and_a_refusal_is_said_in_it() {
        let all = [
            (Tab::Words, Open::Entry("SUS304 No1".into())),
            (Tab::Materials, Open::New),
            (Tab::Materials, Open::Entry("SUS304 No.1".into())),
            (Tab::Companies, Open::New),
            (Tab::Companies, Open::Entry("Khách A".into())),
            (Tab::Companies, Open::Rule("Khách A".into(), None)),
            (Tab::Companies, Open::Rule("Khách A".into(), Some(1))),
            (Tab::Relations, Open::New),
            (Tab::Relations, Open::Entry(kho().quan_he[0].id())),
        ];
        for (tab, what) in all {
            let h = side(tab, what.clone(), Some("Kho từ chối."));
            assert!(h.contains("data-role=\"kho-loi\""), "{what:?} {h}");
            assert_controls_named(&h);
        }
        let h = side(Tab::Companies, Open::Rule("Khách A".into(), Some(1)), None);
        assert!(
            h.contains("V lớn hơn") && h.contains(t("kho.rule_edit")),
            "{h}"
        );
        // Gone from the store meanwhile: no panel, no crash.
        assert!(!side(Tab::Companies, Open::Entry("Khác".into()), None).contains("<aside"));
    }

    #[test]
    fn close_names_are_shown_with_their_reason_and_none_is_picked() {
        let word = || Open::Entry("SUS304 No1".into());
        let h = side(Tab::Words, word(), None);
        assert!(h.contains("Chỉ khác dấu hoặc khoảng trắng"), "{h}");
        assert!(
            h.contains("aria-pressed=\"false\"") && !h.contains("aria-pressed=\"true\""),
            "{h}"
        );
        assert!(h.contains(t("kho.after_pick")), "{h}");
        assert!(!h.contains(t("kho.close_none")), "{h}");
    }

    #[test]
    fn the_lookup_asks_only_for_what_is_typed() {
        let l = |m: &str, from: &str, to: &str| Look {
            material: m.into(),
            from: from.into(),
            to: to.into(),
            company: String::new(),
        };
        assert_eq!(l("", "", "").filter(), Some(json!({ "gioi_han": 200 })));
        assert_eq!(
            l(" SUS304 ", "1.5", "").filter(),
            Some(
                json!({ "gioi_han": 200, "vat_lieu": ["SUS304"], "do_day": { "tu": 1.5, "den": null } })
            )
        );
        assert_eq!(l("", "1.", "").filter().unwrap()["do_day"]["tu"], 1.0);
        assert_eq!(l("", "a", "").filter(), None);
        assert_eq!(
            (grade("SUS304 No1"), grade("ムキ縞板")),
            ("SUS304".into(), "ムキ縞板".into())
        );
        assert_eq!(thicknesses("3 1.5"), Some(vec![1.5, 3.0]));
        assert_eq!(thicknesses(""), Some(vec![]));
        assert_eq!((thicknesses("1,5"), thicknesses("0")), (None, None));
    }

    fn two_names() -> Kho {
        serde_json::from_value(json!({ "cong_ty": [
            { "ten": "ミナト", "nhat": "ミナト", "am": "MINATO", "so_don": 2 },
            { "ten": "ハマ", "nhat": "ハマ", "am_goi_y": "HAMA", "cap_1": "ミナト" },
            { "ten": "KITA", "am": "KITA" },
            { "ten": "SORA", "am": "SORA" },
            { "ten": "ウミ", "nhat": "ウミ", "cap_1": "SORA" }] }))
        .unwrap()
    }

    fn tree(find: &str, branches: &Branches, picked: Option<&str>) -> Vec<(String, usize, bool)> {
        let rows = folded(
            lines(&two_names(), Tab::Companies, find, &UTC),
            branches,
            picked,
        );
        (rows.into_iter())
            .map(|mut l| match l.cells.remove(0) {
                Cell::Company(t) => (l.open.unwrap(), t.kids, t.open),
                c => panic!("{c:?}"),
            })
            .collect()
    }

    fn row(id: &str, kids: usize, open: bool) -> (String, usize, bool) {
        (id.into(), kids, open)
    }

    /// KT-E1, KT-E3: branches are closed until opened; a search opens the ones it found something
    /// in, and its own presses are forgotten with it.
    #[test]
    fn the_tree_opens_what_is_asked_for() {
        let shut = Branches::default();
        let closed = [
            row("ミナト", 1, false),
            row("KITA", 0, false),
            row("SORA", 1, false),
        ];
        assert_eq!(tree("", &shut, None), closed);
        let kept = Branches {
            kept: ["ミナト".to_owned()].into(),
            ..Branches::default()
        };
        let open = [
            row("ミナト", 1, true),
            row("ミナト › ハマ", 0, false),
            row("KITA", 0, false),
            row("SORA", 1, false),
        ];
        assert_eq!(tree("", &kept, None), open);
        let found = [row("ミナト", 1, true), row("ミナト › ハマ", 0, false)];
        assert_eq!(tree("ﾊﾏ", &shut, None), found);
        // The level 1 itself was found: its branch stays as it was.
        assert_eq!(tree("minato", &shut, None), [row("ミナト", 1, false)]);
        let pressed = Branches {
            flipped: ["ミナト".to_owned()].into(),
            ..Branches::default()
        };
        assert_eq!(tree("ﾊﾏ", &pressed, None), [row("ミナト", 1, false)]);
        assert_eq!(
            tree("", &shut, Some("ミナト › ハマ"))[1],
            row("ミナト › ハマ", 0, false)
        );
    }

    /// KT-E4, KT-E5: both names, or which one is missing; either finds the company.
    #[test]
    fn a_company_shows_two_names_and_answers_to_both() {
        let under = |i: usize| second_name(&two_names().cong_ty[i]);
        assert_eq!(under(0), Some(Ok("MINATO".into())));
        assert_eq!(under(1), Some(Err("chưa có phiên âm")));
        assert_eq!(under(2), Some(Err("chưa có tên tiếng Nhật")));
        for typed in ["㈱ミナト 御中", "minato", "ﾐﾅﾄ"] {
            assert_eq!(
                tree(typed, &Branches::default(), None)[0].0,
                "ミナト",
                "{typed}"
            );
        }
    }

    /// KT-E1: the arrow is a named button that says whether the branch is open.
    #[test]
    fn the_arrow_is_a_button_with_a_state() {
        #[component]
        fn Table(open: bool) -> Element {
            let kept = if open {
                ["ミナト".to_owned()].into()
            } else {
                BTreeSet::new()
            };
            let b = Branches {
                kept,
                ..Branches::default()
            };
            let rows = folded(lines(&two_names(), Tab::Companies, "", &UTC), &b, None);
            let on_toggle = use_callback(|_: String| {});
            rsx! { Rows { tab: Tab::Companies, rows: Some(rows), picked: None, on_open: |_| {}, on_toggle } }
        }
        let draw = |open: bool| {
            let mut dom = VirtualDom::new_with_props(Table, TableProps { open });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let h = draw(false);
        assert_eq!(h.matches("aria-expanded=\"false\"").count(), 2, "{h}");
        assert!(
            h.contains("Mở các công ty cấp 2 của ミナト") && !h.contains("ハマ"),
            "{h}"
        );
        assert_controls_named(&h);
        let h = draw(true);
        assert!(
            h.contains("aria-expanded=\"true\"") && h.contains("ハマ"),
            "{h}"
        );
    }

    fn company_line(source: Value) -> String {
        #[component]
        fn Draw(source: Option<CompanySource>) -> Element {
            let act = use_callback(|_: Act| {});
            let asks = source.as_ref().map(|s| s.hoi.clone()).unwrap_or_default();
            rsx! {
                CompanyLine { source, disabled: false, display: UTC, act }
                Asks { asks, kho: two_names(), disabled: false, act }
            }
        }
        let source = serde_json::from_value(source).unwrap();
        let mut dom = VirtualDom::new_with_props(Draw, DrawProps { source });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// KT-E10, KT-E11, KT-E12 on the screen.
    #[test]
    fn the_company_line_tells_its_state() {
        let d23 = 1_798_012_800;
        assert!(company_line(Value::Null).contains("Chưa đặt database giá"));
        let h = company_line(json!({ "luc": d23, "luc_duoc": d23, "so": 12 }));
        assert!(
            h.contains("Nguồn: database giá · 12 công ty · lấy lúc 23/12/2026 08:00:00"),
            "{h}"
        );
        assert!(!h.contains("kho-van-lay"), "{h}");
        let h = company_line(json!({ "luc": d23, "loi": "database trả lời quá lâu" }));
        assert!(h.contains("Không lấy được công ty lúc 23/12/2026 08:00:00 (database trả lời quá lâu). Chưa lấy được lần nào."), "{h}");
        let h = company_line(json!({ "luc": d23, "loi": "thiếu 7 trong 12 công ty", "mat": 7 }));
        assert!(h.contains("kho-van-lay"), "{h}");
        assert_controls_named(&h);
    }

    /// KT-E7 on the screen: one question a company, a "yes" for each one it may be.
    #[test]
    fn a_question_names_both_sides() {
        let h = company_line(json!({ "so": 5, "hoi": [
            { "am": "MINATO KOGYO", "nhat": "ミナト工業", "giong": [{ "ten": "ミナト" }] },
            { "am": "HAMA", "giong": [{ "ten": "ハマ", "cap_1": "ミナト" }, { "ten": "KITA" }] },
            { "am": "C", "giong": [] }, { "am": "D", "giong": [] }] }));
        assert_eq!(h.matches("data-role=\"kho-dung\"").count(), 3, "{h}");
        assert!(
            h.contains("MINATO KOGYO") && h.contains("ミナト工業"),
            "{h}"
        );
        assert!(h.contains("ハマ (Cấp 2 của ミナト)"), "{h}");
        assert!(h.contains("Cần xác nhận (4)"), "{h}");
        assert_controls_named(&h);
    }

    /// KT-E13 on the screen: the suggestion is in the box and called one.
    #[test]
    fn a_suggested_reading_is_called_one() {
        let draw = |id: &str| {
            #[component]
            fn Names(id: String) -> Element {
                let this = two_names().company(&id).cloned().unwrap();
                let act = use_callback(|_: Act| {});
                rsx! { TwoNames { this, disabled: false, act } }
            }
            let mut dom = VirtualDom::new_with_props(Names, NamesProps { id: id.into() });
            dom.rebuild_in_place();
            dioxus_ssr::render(&dom)
        };
        let h = draw("ミナト › ハマ");
        assert!(
            h.contains("value=\"HAMA\"") && h.contains(t("kho.reading_suggested")),
            "{h}"
        );
        let h = draw("ミナト");
        assert!(
            h.contains("value=\"MINATO\"") && !h.contains(t("kho.reading_suggested")),
            "{h}"
        );
    }

    /// Invented: a group of two branches, who orders through it, and a company outside.
    fn firm() -> Kho {
        let rule = |id: i64, text: &str| json!({ "id": id, "nhom": "uon", "noi_dung": text, "can_cu": "đơn 900112", "ngay": "2026-12-01", "may": "may-01" });
        serde_json::from_value(json!({
            "cong_ty": [
                { "ten": "丘工業", "so_don": 1 },
                { "ten": "港鋼材 東浜", "id_nhom": 3, "so_don": 2, "quy_chuan": [rule(1, "riêng")] },
                { "ten": "空機械", "cap_1": "港鋼材 東浜", "id_nhom": 3, "qua": ["港鋼材 東浜"], "so_don": 1 },
                { "ten": "港鋼材 西浜", "id_nhom": 3, "so_don": 1 }],
            "nhom_ct": [{ "id": 3, "ten": "港鋼材", "am": "MINATO", "phan_chung": "港鋼材",
                "thanh_vien": ["港鋼材 東浜", "港鋼材 西浜"], "so_don": 5, "chua_ro": 1, "quy_chuan": [rule(2, "chung")] }],
            "cho_nhom": {
                "don": [{ "id": 7, "ma": "900100", "khach": "MINATO", "id_nhom": 3 }, { "id": 8, "ma": "900101", "khach": "MINATO", "id_nhom": 3, "sau": true }],
                "cong_ty": [{ "ten": "港鋼材工業", "id_nhom": 3 }] }
        }))
        .unwrap()
    }

    /// Name, what it hangs from, what it is.
    fn firm_tree(find: &str) -> Vec<(String, Option<String>, Cell)> {
        (lines(&firm(), Tab::Companies, find, &UTC).into_iter())
            .map(|l| match &l.cells[0] {
                Cell::Company(t) => (t.name.clone(), t.up.clone(), l.cells[1].clone()),
                c => panic!("{c:?}"),
            })
            .collect()
    }

    #[test]
    fn a_group_is_a_branch_of_the_tree() {
        let row = |name: &str, up: Option<&str>, what: &str| {
            (
                name.to_owned(),
                up.map(str::to_owned),
                Cell::Text(what.into()),
            )
        };
        let up = Some("nhom:3");
        let all = [
            row("港鋼材", None, "Nhóm"),
            row("港鋼材 東浜", up, "Chi nhánh"),
            row("港鋼材 西浜", up, "Chi nhánh"),
            row("空機械", up, "Đặt qua nhóm"),
            row("丘工業", None, "Cấp 1"),
        ];
        assert_eq!(firm_tree(""), all);
        // The group's own name and standards bring all of it; one branch comes under its group.
        assert_eq!(firm_tree("minato"), all[..4]);
        assert_eq!(firm_tree("chung"), all[..4]);
        assert_eq!(firm_tree("西浜"), [all[0].clone(), all[2].clone()]);
        assert_eq!(firm_tree("丘"), all[4..]);
    }

    #[test]
    fn a_standard_says_whose_it_is() {
        let k = firm();
        let aim = |o: &Owner, rule: Option<i64>, scope: &str| {
            let mut v = json!({});
            o.aim(&mut v, rule, scope);
            v
        };
        let (east, west) = ("港鋼材 東浜", "港鋼材 西浜");
        let b = Owner::of_company(k.company(east).unwrap(), &k);
        assert_eq!(b.scopes.len(), 2);
        assert_eq!(aim(&b, None, ""), json!({ "id_nhom": 3 }));
        let one = json!({ "cong_ty": { "ten": east }, "ca_nhom": false });
        assert_eq!(aim(&b, None, east), one);
        assert_eq!(aim(&b, Some(1), east), json!({}));
        assert_eq!(aim(&b, Some(1), ""), json!({ "ca_nhom": true }));
        let g = Owner::of_group(&k.nhom_ct[0], &k);
        assert_eq!(g.scopes.len(), 3);
        assert_eq!(aim(&g, None, ""), json!({ "id_nhom": 3 }));
        assert_eq!(aim(&g, Some(2), ""), json!({}));
        let one = json!({ "cong_ty": { "ten": west }, "ca_nhom": false });
        assert_eq!(aim(&g, Some(2), west), one);
        let alone = Owner::of_company(k.company("丘工業").unwrap(), &k);
        assert!(alone.scopes.is_empty());
        assert_eq!(
            aim(&alone, None, ""),
            json!({ "cong_ty": { "ten": "丘工業" } })
        );
        assert_eq!(aim(&alone, Some(1), ""), json!({}));
    }

    fn firm_side(what: Open) -> String {
        #[component]
        fn FirmSide(what: Open) -> Element {
            let act = use_callback(|_: Act| {});
            let show = use_callback(|_: Open| {});
            let close = use_callback(|()| {});
            rsx! { Side { kho: firm(), tab: Tab::Companies, what, refused: None, disabled: false, display: UTC, act, show, close } }
        }
        let mut dom = VirtualDom::new_with_props(FirmSide, FirmSideProps { what });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_panels_of_a_group_and_a_branch() {
        let h = firm_side(Open::Entry("nhom:3".into()));
        assert!(h.contains("5 đơn, 1 đơn chưa rõ chi nhánh"), "{h}");
        assert!(h.contains("chung") && h.contains("kho-bo-nhom"), "{h}");
        assert_eq!(h.matches(">Gỡ<").count(), 2, "{h}");
        assert!(h.contains("kho-dat-qua"), "{h}");
        assert_controls_named(&h);
        // Shared standards come before its own.
        let h = firm_side(Open::Entry("港鋼材 東浜".into()));
        let at = |s: &str| h.find(s).unwrap_or_else(|| panic!("{s}: {h}"));
        assert!(at("kho-chung") < at("kho-quy-chuan"));
        assert!(at("Chi nhánh của nhóm 港鋼材") < at("kho-ra-nhom"));
        assert_controls_named(&h);
        let h = firm_side(Open::Rule("港鋼材 東浜".into(), None));
        assert!(
            h.contains("Cả nhóm") && h.contains("Chỉ chi nhánh này"),
            "{h}"
        );
        assert_controls_named(&h);
        let h = firm_side(Open::Rule("丘工業".into(), None));
        assert!(!h.contains("kho-pham-vi"), "{h}");
        let h = firm_side(Open::NewGroup);
        assert!(h.contains("Phần tên chung"), "{h}");
        assert_controls_named(&h);
    }

    #[test]
    fn what_waits_for_a_branch_is_asked() {
        #[component]
        fn Waiting() -> Element {
            let act = use_callback(|_: Act| {});
            let kho = firm();
            rsx! { BranchAsks { asks: kho.cho_nhom.clone(), kho, disabled: false, act } }
        }
        let mut dom = VirtualDom::new(Waiting);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert!(h.contains("Cần xác nhận (3)"), "{h}");
        assert!(
            h.contains("Đơn 900100 ghi 「MINATO」. Chi nhánh nào?"),
            "{h}"
        );
        assert!(
            h.contains("「港鋼材工業」 có thuộc nhóm 港鋼材 không?"),
            "{h}"
        );
        // One of the orders was put off already.
        assert_eq!(h.matches(">Để sau<").count(), 2, "{h}");
        assert_controls_named(&h);
    }

    #[test]
    fn a_plate_without_its_branch_shows_the_group() {
        let mut k = firm();
        let plate = |v: Value| serde_json::from_value(v).unwrap();
        k.tam = Some(vec![
            plate(json!({ "ma": "1", "khach": "港鋼材 東浜", "nhom": "港鋼材" })),
            plate(json!({ "ma": "2", "nhom": "港鋼材" })),
        ]);
        let of = |i: usize| lines(&k, Tab::Plates, "", &UTC).remove(i).cells.remove(5);
        assert_eq!(of(0), Cell::Text("港鋼材 東浜".into()));
        assert_eq!(of(1), Cell::Text("港鋼材 (chưa rõ chi nhánh)".into()));
        let look = Look {
            company: "東浜".into(),
            ..Look::default()
        };
        let asks = |look: &Look, only| lookup(look, only).unwrap().get("chi_chi_nhanh").cloned();
        assert_eq!(asks(&look, false), None);
        assert_eq!(asks(&look, true), Some(true.into()));
        assert_eq!(asks(&Look::default(), true), None);
    }

    #[test]
    fn a_panel_beside_the_table_takes_the_room_of_the_merged_names() {
        #[component]
        fn Table(beside: bool) -> Element {
            let on_toggle = use_callback(|_: String| {});
            rsx! { Rows { tab: Tab::Companies, rows: None, beside, picked: None, on_open: |_| {}, on_toggle } }
        }
        let head = |beside: bool| {
            let mut dom = VirtualDom::new_with_props(Table, TableProps { beside });
            dom.rebuild_in_place();
            let html = dioxus_ssr::render(&dom);
            let end = html.find(t("kho.c_merged")).unwrap();
            html[html[..end].rfind("<th").unwrap()..end].to_owned()
        };
        assert!(head(false).contains("table-cell"));
        assert!(head(true).contains("hidden") && !head(true).contains("table-cell"));
    }

    /// G21: an order writes a company as `A › B`, or as a name that was merged since.
    #[test]
    fn a_name_in_an_order_finds_its_entry() {
        let kho: Kho = serde_json::from_value(json!({
            "cong_ty": [{ "ten": "Chi nhánh", "cap_1": "Hãng B" }, { "ten": "Chi nhánh", "cap_1": "Hãng A" },
                { "ten": "Hãng A", "gop": ["Hãng cũ"] }],
            "vat_lieu": [{ "ten": "SPCC" }]
        }))
        .unwrap();
        let of = |k: Known| entry_of(&k, &kho, &Facts::default());
        let firm = |s: &str| of(Known::Firm(s.into()));
        assert_eq!(
            firm("Hãng A › Chi nhánh").as_deref(),
            Some("Hãng A › Chi nhánh")
        );
        assert_eq!(firm("Hãng cũ").as_deref(), Some("Hãng A"));
        assert_eq!(firm("Không có"), None);
        assert_eq!(of(Known::Material("SPCC".into())).as_deref(), Some("SPCC"));
        assert_eq!(of(Known::Work("Bẻ".into())), None);
    }
}

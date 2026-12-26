//! G18i M3, articles 4.10, 4.15 and 4.16: the diagrams of the store. One shows its parts and the
//! relations between them, six show the names themselves in columns. They are laid out here and drawn
//! by the drawing code of the Workflow tab.

use ahw_core::plugin_kho::{Company, Kho};
use ahw_core::plugin_kho_du::{
    Detail, ORDERS, Order, Orders, PRICE_KINDS, Row, answer, query, text,
};
use ahw_core::plugin_kho_mt::{ARROWS, Arrow, Arrows, Branch, End, Relation, Relations};
use dioxus::prelude::*;
use serde_json::{Map as Answers, Value, json};
use std::collections::{BTreeMap, BTreeSet};

use crate::canvas::geometry::{ZOOM_STEP, clamp_zoom, zoom_percent};
use crate::plugin_kho::{NOTE, SMALL, focus};
use crate::plugin_kho_bang::{Note, use_kept_talk};
use crate::plugin_kho_cap::{IdButton, arrows_of, entry_link, place_of, place_of_table};
use crate::plugin_kho_ho_so::{Go, grid, head};
use crate::plugin_kho_muc::{Facts, Part, Place, dot, level_words, thousands, whole_table};
use crate::plugin_tab::Run;
use crate::quy_trinh::hinh::{Card, Paint, Picture, Wire, Words};
use crate::quy_trinh::ve::{Drawing, Joint, Lit, Tag};
use crate::strings::t;

const RELATIONS: &str = "dn_quan_he";

/// Which diagram is shown, of which company, and what is chosen in it. The screen keeps it, so that
/// "Về nơi đang làm" finds it as it was.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Chart {
    pub map: Map,
    /// The ID of the company of the diagram with orders; empty for the one with most of them.
    pub firm: String,
    /// The key of a box, a line, or the words on a joint.
    pub chosen: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Map {
    #[default]
    Whole,
    Surfaces,
    Cutting,
    Dies,
    Prices,
    Standards,
    Orders,
}

const MAPS: [(Map, &str); 7] = [
    (Map::Whole, "kho.map_whole"),
    (Map::Surfaces, "kho.map_surfaces"),
    (Map::Cutting, "kho.map_cutting"),
    (Map::Dies, "kho.map_dies"),
    (Map::Prices, "kho.map_prices"),
    (Map::Standards, "kho.map_standards"),
    (Map::Orders, "kho.map_orders"),
];

/// A column of a diagram: its title and the level of its names.
type Head = (&'static str, u8);

/// The words on a joint, the relations of the store it stands for, and, when it stands for none, what
/// it is worked out from.
struct Tie {
    words: &'static str,
    relations: &'static [&'static str],
    from: &'static str,
}

const fn tie(words: &'static str, relations: &'static [&'static str]) -> Tie {
    Tie {
        words,
        relations,
        from: "",
    }
}

const THROUGH_GRADE: Tie = Tie {
    words: "kho.tie_materials",
    relations: &[],
    from: "kho.from_grade",
};
const THROUGH_BRANCH: Tie = Tie {
    words: "kho.tie_branch",
    relations: &[],
    from: "kho.from_branch",
};

impl Map {
    fn columns(self) -> (&'static [Head], &'static [Tie]) {
        const GROUP: Head = ("kho.col_group", 1);
        const GRADE: Head = ("kho.col_grade", 1);
        const MATERIAL: Head = ("kho.materials", 1);
        const FIRM: Head = ("kho.companies", 1);
        const STEP: Head = ("kho.steps", 1);
        match self {
            Map::Whole => (&[], &[]),
            Map::Surfaces => (
                &[GROUP, GRADE, MATERIAL, ("kho.col_surface", 1)],
                const {
                    &[
                        tie("kho.tie_grades", &["Q-QH-0002"]),
                        tie("kho.tie_materials", &["Q-QH-0001"]),
                        tie("kho.tie_surface", &["Q-QH-0003"]),
                    ]
                },
            ),
            Map::Cutting => (
                &[GROUP, MATERIAL, ("kho.col_cutting", 1)],
                const { &[THROUGH_GRADE, tie("kho.tie_cut", &["Q-QH-0005"])] },
            ),
            Map::Dies => (
                &[
                    GRADE,
                    ("kho.col_bend_kind", 1),
                    ("kho.dies", 3),
                    ("kho.col_die_kind", 1),
                ],
                const {
                    &[
                        tie("kho.tie_bend_kind", &["Q-QH-0006"]),
                        tie("kho.tie_die", &["Q-QH-0012"]),
                        tie("kho.tie_die_kind", &["Q-QH-0013", "Q-QH-0014", "Q-QH-0015"]),
                    ]
                },
            ),
            Map::Prices => (
                &[
                    ("kho.col_step_group", 1),
                    STEP,
                    ("kho.col_price", 1),
                    ("kho.col_branch", 1),
                ],
                const {
                    &[
                        tie("kho.tie_steps", &["Q-QH-0010"]),
                        tie("kho.tie_price", &["Q-QH-0026"]),
                        THROUGH_BRANCH,
                    ]
                },
            ),
            Map::Standards => (
                &[FIRM, ("kho.standards", 4), STEP],
                const {
                    &[
                        tie("kho.tie_standard", &["Q-QH-0038"]),
                        tie("kho.tie_about", &["Q-QH-0018"]),
                    ]
                },
            ),
            Map::Orders => (
                &[FIRM, ("kho.c_order", 3), ("kho.c_plate", 3), MATERIAL],
                const {
                    &[
                        tie("kho.tie_order", &["Q-QH-0039"]),
                        tie("kho.tie_plate", &["Q-QH-0041"]),
                        tie("kho.tie_made_of", &["Q-QH-0011"]),
                    ]
                },
            ),
        }
    }

    /// The tables it is drawn from, beside the names the screen already has.
    fn tables(self) -> &'static [&'static str] {
        match self {
            Map::Surfaces => &["be_mat"],
            Map::Dies => &["khuon", "be_90", "be_thu", "be_nhon", "be_nhon_r"],
            Map::Prices => &["cong_doan", PRICE_KINDS],
            Map::Standards => &["cong_doan"],
            _ => &[],
        }
    }
}

/// How many of the newest orders of a company are drawn.
const NEWEST: usize = 30;
/// How many boxes of a column are drawn; the lists below the diagram hold them all.
const MOST: usize = 40;

/// A box of a column. Without an ID the store has no such name.
#[derive(Debug, Clone, PartialEq, Default)]
struct Cell {
    name: String,
    ma: String,
}

/// From one box to the next: the relation, and the rows of the store that say it.
#[derive(Debug, Clone, PartialEq, Default)]
struct Step {
    relation: &'static str,
    rows: Vec<String>,
}

/// One row of facts, a box in each column where it has something.
#[derive(Debug, Clone, PartialEq, Default)]
struct Line {
    cells: Vec<Option<Cell>>,
    steps: Vec<Step>,
}

/// A line of the diagram, between column `at` and the next.
#[derive(Debug, Clone, PartialEq)]
struct Link {
    key: String,
    at: usize,
    a: String,
    b: String,
    relation: &'static str,
    rows: Vec<String>,
}

/// Everything a diagram of columns holds, in the order it is drawn.
#[derive(Debug, Clone, PartialEq, Default)]
struct Columns {
    cells: Vec<Vec<(String, Cell)>>,
    links: Vec<Link>,
    /// The keys of the boxes of each row.
    lines: Vec<Vec<Option<String>>>,
}

fn key_of(col: usize, c: &Cell) -> String {
    let own = if c.ma.is_empty() { &c.name } else { &c.ma };
    format!("{col}|{own}")
}

impl Columns {
    /// Each box and each line once. A column follows the one before it: a box stands at the mean
    /// height of what it is joined to.
    fn of(all: &[Line], columns: usize) -> Columns {
        let mut cells: Vec<Vec<(String, Cell)>> = vec![vec![]; columns];
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut links: Vec<Link> = vec![];
        let mut linked: BTreeMap<String, usize> = BTreeMap::new();
        let mut lines = vec![];
        for l in all {
            let keys: Vec<Option<String>> = (l.cells.iter().enumerate())
                .map(|(i, c)| c.as_ref().map(|c| key_of(i, c)))
                .collect();
            for (i, (key, c)) in keys.iter().zip(&l.cells).enumerate() {
                if let (Some(key), Some(c)) = (key, c)
                    && seen.insert(key.clone())
                {
                    cells[i].push((key.clone(), c.clone()));
                }
            }
            for (at, (ends, step)) in keys.windows(2).zip(&l.steps).enumerate() {
                let [Some(a), Some(b)] = ends else { continue };
                let key = format!("e|{a}>{b}");
                let i = *linked.entry(key.clone()).or_insert_with(|| {
                    links.push(Link {
                        key,
                        at,
                        a: a.clone(),
                        b: b.clone(),
                        relation: step.relation,
                        rows: vec![],
                    });
                    links.len() - 1
                });
                for r in &step.rows {
                    if !links[i].rows.contains(r) {
                        links[i].rows.push(r.clone());
                    }
                }
            }
            lines.push(keys);
        }
        for i in 1..columns {
            let above: BTreeMap<&str, usize> = (cells[i - 1].iter().enumerate())
                .map(|(n, c)| (c.0.as_str(), n))
                .collect();
            let mut mean: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
            for l in links.iter().filter(|l| l.at == i - 1) {
                let m = mean.entry(&l.b).or_default();
                *m = (m.0 + above[l.a.as_str()], m.1 + 1);
            }
            let place = |key: &str| mean.get(key).map_or(f64::MAX, |m| m.0 as f64 / m.1 as f64);
            let mut sorted = cells[i].clone();
            sorted.sort_by(|a, b| place(&a.0).total_cmp(&place(&b.0)));
            cells[i] = sorted;
        }
        Columns {
            cells,
            links,
            lines,
        }
    }

    /// Whether a row runs through what is chosen.
    fn takes(&self, line: &[Option<String>], chosen: &str) -> bool {
        let both = |at: usize| {
            line.get(at..at + 2)
                .and_then(|e| e[0].as_ref().zip(e[1].as_ref()))
        };
        if let Some(at) = joint_of(chosen) {
            return both(at).is_some();
        }
        match self.links.iter().find(|l| l.key == chosen) {
            Some(l) => both(l.at).is_some_and(|(a, b)| *a == l.a && *b == l.b),
            None => line.iter().flatten().any(|k| k == chosen),
        }
    }

    /// The boxes and lines of the rows that run through what is chosen.
    fn lit(&self, chosen: &str) -> BTreeSet<String> {
        let mut all = BTreeSet::from([chosen.to_owned()]);
        for line in self.lines.iter().filter(|l| self.takes(l, chosen)) {
            all.extend(line.iter().flatten().cloned());
            for ends in line.windows(2) {
                if let [Some(a), Some(b)] = ends {
                    all.insert(format!("e|{a}>{b}"));
                }
            }
        }
        all
    }

    /// The boxes that are drawn, at most so many in a column: first those of the rows chosen.
    fn drawn(&self, chosen: Option<&str>, most: usize) -> BTreeSet<&str> {
        let mut room = vec![most; self.cells.len()];
        let mut all: BTreeSet<&str> = BTreeSet::new();
        let is_first = |l: &&Vec<Option<String>>| chosen.is_some_and(|c| self.takes(l, c));
        let first = self.lines.iter().filter(is_first);
        for line in first.chain(self.lines.iter().filter(|l| !is_first(l))) {
            for (i, key) in line.iter().enumerate() {
                let Some(key) = key else { continue };
                if room[i] > 0 && all.insert(key) {
                    room[i] -= 1;
                }
            }
        }
        all
    }

    fn cell(&self, key: &str) -> Option<(usize, &Cell)> {
        (self.cells.iter().enumerate())
            .find_map(|(i, col)| Some((i, &col.iter().find(|c| c.0 == key)?.1)))
    }
}

/// `q|1`: the words on the second joint.
fn joint_of(key: &str) -> Option<usize> {
    key.strip_prefix("q|")?.parse().ok()
}

/// The names of the store and the rows the diagrams are drawn from.
struct Source<'a> {
    kho: &'a Kho,
    facts: &'a Facts,
    rows: &'a Facts,
}

impl Source<'_> {
    fn named(&self, kind: &str, name: Option<&str>) -> Option<Cell> {
        let name = name.filter(|n| !n.is_empty())?;
        Some(Cell {
            name: name.to_owned(),
            ma: self.facts.name_id(kind, name).unwrap_or_default(),
        })
    }

    /// The row of a table with this name.
    fn row(&self, table: &str, name: Option<&str>) -> Option<Cell> {
        let name = name.filter(|n| !n.is_empty())?;
        let of = |r: &Row, k: &str| r.get(k).map(text).unwrap_or_default();
        let row = self.rows.rows(table).iter().find(|r| of(r, "ten") == name);
        Some(Cell {
            name: name.to_owned(),
            ma: row.map(|r| of(r, "ma_id")).unwrap_or_default(),
        })
    }

    fn firm(c: &Company) -> Option<Cell> {
        Some(Cell {
            name: c.ten.clone(),
            ma: c.ma_id.clone().unwrap_or_default(),
        })
    }

    fn surfaces(&self) -> Vec<Line> {
        let one = |m: &ahw_core::plugin_kho::Material| {
            let grade = self.named("Mác", m.mac.as_deref());
            let ma = m.ma_id.clone().unwrap_or_default();
            let own = |relation| Step {
                relation,
                rows: vec![ma.clone()],
            };
            Line {
                steps: vec![
                    Step {
                        relation: "Q-QH-0002",
                        rows: (grade.iter().map(|g| g.ma.clone())).collect(),
                    },
                    own("Q-QH-0001"),
                    own("Q-QH-0003"),
                ],
                cells: vec![
                    self.named("Nhóm vật liệu", m.ho.as_deref()),
                    grade,
                    Some(Cell {
                        name: m.ten.clone(),
                        ma: ma.clone(),
                    }),
                    self.row("be_mat", m.be_mat.as_deref()),
                ],
            }
        };
        self.kho.vat_lieu.iter().map(one).collect()
    }

    fn cutting(&self) -> Vec<Line> {
        let one = |m: &ahw_core::plugin_kho::Material| {
            let ma = m.ma_id.clone().unwrap_or_default();
            let own = |relation| Step {
                relation,
                rows: vec![ma.clone()],
            };
            Line {
                cells: vec![
                    self.named("Nhóm vật liệu", m.ho.as_deref()),
                    Some(Cell {
                        name: m.ten.clone(),
                        ma: ma.clone(),
                    }),
                    self.named("Chế độ cắt", m.che_do_cat.as_deref()),
                ],
                steps: vec![own(""), own("Q-QH-0005")],
            }
        };
        self.kho.vat_lieu.iter().map(one).collect()
    }

    fn dies(&self) -> Vec<Line> {
        let of = |r: &Row, k: &str| r.get(k).map(text).unwrap_or_default();
        // The rows that bend one kind on one die, and the materials of a grade that are that kind.
        let mut bends: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        for table in &Map::Dies.tables()[1..] {
            for r in self.rows.rows(table) {
                let pair = (of(r, "loai"), of(r, "khuon"));
                bends.entry(pair).or_default().push(of(r, "ma_id"));
            }
        }
        let mut grades: BTreeMap<&str, Vec<(&str, Vec<String>)>> = BTreeMap::new();
        for m in &self.kho.vat_lieu {
            let (Some(kind), Some(grade)) = (m.loai.as_deref(), m.mac.as_deref()) else {
                continue;
            };
            let all = grades.entry(kind).or_default();
            let i = all.iter().position(|g| g.0 == grade).unwrap_or_else(|| {
                all.push((grade, vec![]));
                all.len() - 1
            });
            all[i].1.extend(m.ma_id.clone());
        }
        let dies = self.rows.rows("khuon");
        let kind_of_die = |name: &str| {
            let r = dies.iter().find(|r| of(r, "ten") == name)?;
            Some((of(r, "kieu"), of(r, "ma_id"))).filter(|k| !k.0.is_empty())
        };
        let line = |grade: Option<&(&str, Vec<String>)>, kind: &str, die: &str, rows: &[String]| {
            let shape = kind_of_die(die);
            Line {
                cells: vec![
                    self.named("Mác", grade.map(|g| g.0)),
                    self.named("Loại bẻ", Some(kind)),
                    self.row("khuon", Some(die)),
                    self.named("Kiểu khuôn", shape.as_ref().map(|k| k.0.as_str())),
                ],
                steps: vec![
                    Step {
                        relation: "Q-QH-0006",
                        rows: grade.map(|g| g.1.clone()).unwrap_or_default(),
                    },
                    Step {
                        relation: "Q-QH-0012",
                        rows: rows.to_vec(),
                    },
                    Step {
                        relation: match shape.as_ref().map(|k| k.0.as_str()) {
                            Some("U") => "Q-QH-0014",
                            Some("E") => "Q-QH-0015",
                            _ => "Q-QH-0013",
                        },
                        rows: shape.into_iter().map(|k| k.1).collect(),
                    },
                ],
            }
        };
        let mut all = vec![];
        for ((kind, die), rows) in &bends {
            match grades.get(kind.as_str()) {
                Some(g) => all.extend(g.iter().map(|g| line(Some(g), kind, die, rows))),
                None => all.push(line(None, kind, die, rows)),
            }
        }
        // A grade whose kind has no numbers yet, and a die nobody bends on, are names all the same.
        for (kind, some) in &grades {
            if !bends.keys().any(|b| b.0 == *kind) {
                all.extend(some.iter().map(|g| line(Some(g), kind, "", &[])));
            }
        }
        all.extend(dies.iter().map(|r| line(None, "", &of(r, "ten"), &[])));
        all
    }

    /// A line for each kind of price a kind of work is counted by. A kind of work without one keeps its
    /// line, the columns of the prices stay empty.
    fn prices(&self) -> Vec<Line> {
        let of = |r: &Row, k: &str| r.get(k).map(text).unwrap_or_default();
        let step = |relation, r: &Row| Step {
            relation,
            rows: vec![of(r, "ma_id")],
        };
        let mut all = vec![];
        for r in self.rows.rows("cong_doan") {
            let work = of(r, "ten");
            let line = Line {
                cells: vec![
                    self.named("Nhóm công đoạn", Some(&of(r, "nhom"))),
                    self.row("cong_doan", Some(&work)),
                    None,
                    None,
                ],
                steps: vec![step("Q-QH-0010", r)],
            };
            let from = all.len();
            for k in self.rows.rows(PRICE_KINDS) {
                if !of(k, "cong_doan").split(',').any(|w| w.trim() == work) {
                    continue;
                }
                let mut one = line.clone();
                one.cells[2] = self.row(PRICE_KINDS, Some(&of(k, "ten")));
                one.cells[3] = self.named("Nhánh giá", Some(&of(k, "nhanh")));
                one.steps.extend([step("Q-QH-0026", k), step("", k)]);
                all.push(one);
            }
            if all.len() == from {
                all.push(line);
            }
        }
        all
    }

    fn standards(&self) -> Vec<Line> {
        let firms = (self.kho.cong_ty.iter()).map(|c| (Self::firm(c), &c.quy_chuan));
        let groups = (self.kho.nhom_ct.iter()).map(|g| {
            let cell = Cell {
                name: g.ten.clone(),
                ma: g.ma_id.clone().unwrap_or_default(),
            };
            (Some(cell), &g.quy_chuan)
        });
        let mut all = vec![];
        for (owner, rules) in groups.chain(firms) {
            for q in rules {
                let ma = format!("L-QC-{:04}", q.id);
                let own = |relation| Step {
                    relation,
                    rows: vec![ma.clone()],
                };
                all.push(Line {
                    cells: vec![
                        owner.clone(),
                        Some(Cell {
                            name: q.noi_dung.clone(),
                            ma: ma.clone(),
                        }),
                        self.row("cong_doan", q.cong_doan.as_deref()),
                    ],
                    steps: vec![own("Q-QH-0038"), own("Q-QH-0018")],
                });
            }
        }
        all
    }

    fn orders(&self, firm: &Company, all: &[(Order, Option<Detail>)]) -> Vec<Line> {
        let material = |name: &str| {
            let name = Some(name).filter(|n| !n.is_empty())?;
            let m = (self.kho.vat_lieu.iter())
                .find(|m| m.ten == name || m.bi_danh.iter().any(|b| b == name));
            Some(Cell {
                name: m.map_or(name, |m| m.ten.as_str()).to_owned(),
                ma: m.and_then(|m| m.ma_id.clone()).unwrap_or_default(),
            })
        };
        let mut lines = vec![];
        for (order, detail) in all {
            let cell = Cell {
                name: order.ma.clone(),
                ma: order.ma_id.clone().unwrap_or_default(),
            };
            let plates = detail.iter().flat_map(|d| &d.tam);
            let before = lines.len();
            for p in plates {
                let ma = format!("D-TAM-{}-{}", text(&order.id), p.ten);
                let own = |relation| Step {
                    relation,
                    rows: vec![ma.clone()],
                };
                let name = t("kho.plate_of").replace("{don}", &order.ma);
                lines.push(Line {
                    cells: vec![
                        Self::firm(firm),
                        Some(cell.clone()),
                        Some(Cell {
                            name: name.replace("{tam}", &p.ten),
                            ma: ma.clone(),
                        }),
                        material(&text(&p.vat_lieu)),
                    ],
                    steps: vec![
                        Step {
                            relation: "Q-QH-0039",
                            rows: vec![cell.ma.clone()],
                        },
                        own("Q-QH-0041"),
                        own("Q-QH-0011"),
                    ],
                });
            }
            if lines.len() == before {
                lines.push(Line {
                    steps: vec![Step {
                        relation: "Q-QH-0039",
                        rows: vec![cell.ma.clone()],
                    }],
                    cells: vec![Self::firm(firm), Some(cell), None, None],
                });
            }
        }
        lines
    }
}

/// The orders of a company, newest first, as many as are drawn.
fn newest(all: Option<&Orders>, firm: &Company) -> (Vec<Order>, usize) {
    let own: Vec<&Order> = (all.iter().flat_map(|a| &a.don))
        .filter(|o| o.khach.split('›').any(|n| firm.is_called(n)))
        .collect();
    (
        own.iter().take(NEWEST).cloned().cloned().collect(),
        own.len(),
    )
}

const COL: f64 = 200.0;
const GAP: f64 = 130.0;
const ROW: f64 = 44.0;
const BOX_H: f64 = 34.0;
const TOP: f64 = 66.0;

/// As much of a name as a box holds; a full-width letter takes the room of two.
fn fitted(name: &str, room: usize) -> String {
    let mut used = 0;
    let mut out = String::new();
    for c in name.chars() {
        used += if u32::from(c) > 0x2e7f { 2 } else { 1 };
        if used > room {
            return out + "…";
        }
        out.push(c);
    }
    out
}

/// What the drawing code is given.
#[derive(Debug, Clone, PartialEq, Default)]
struct Sketch {
    picture: Picture,
    joints: Vec<Joint>,
    glow: Option<BTreeSet<String>>,
}

fn sketch_columns(map: Map, all: &Columns, chosen: Option<&str>) -> Sketch {
    let (heads, ties) = map.columns();
    let shown = all.drawn(chosen, MOST);
    let glow = chosen.map(|c| all.lit(c));
    let x = |i: usize| 12.0 + i as f64 * (COL + GAP);
    let mut picture = Picture {
        w: x(heads.len()) - GAP + 12.0,
        ..Picture::default()
    };
    let mut at: BTreeMap<&str, f64> = BTreeMap::new();
    let mut most = 1;
    for (i, ((title, level), cells)) in heads.iter().zip(&all.cells).enumerate() {
        let own: Vec<&(String, Cell)> =
            (cells.iter().filter(|c| shown.contains(c.0.as_str()))).collect();
        most = most.max(own.len());
        let count = if own.len() == cells.len() {
            thousands(cells.len() as u64)
        } else {
            t("kho.some_of")
                .replace("{n}", &own.len().to_string())
                .replace("{m}", &thousands(cells.len() as u64))
        };
        picture.heads.push(Words {
            x: x(i) + COL / 2.0,
            y: 28.0,
            text: format!("{} ({count})", t(title)),
            middle: true,
            card: None,
        });
        for (n, (key, c)) in own.into_iter().enumerate() {
            let y = TOP + n as f64 * ROW;
            at.insert(key, y);
            let unknown = c.ma.is_empty();
            let mut aria = format!("{} {}", t(title), c.name);
            if unknown {
                aria = format!("{aria}, {}", t("kho.not_listed"));
            }
            picture.cards.push(Card {
                key: key.clone(),
                x: x(i),
                y,
                w: COL,
                h: BOX_H,
                rx: 8.0,
                paint: Paint::Level(*level),
                title: fitted(&c.name, 20),
                line: String::new(),
                more: None,
                tag: None,
                dashed: unknown,
                below: None,
                no: None,
                aria,
            });
        }
    }
    picture.h = TOP + most as f64 * ROW + 6.0;
    let mut joints = vec![];
    for l in &all.links {
        let (Some(a), Some(b)) = (at.get(l.a.as_str()), at.get(l.b.as_str())) else {
            continue;
        };
        let (x1, x2) = (x(l.at) + COL, x(l.at + 1) - 2.0);
        let (y1, y2, m) = (a + BOX_H / 2.0, b + BOX_H / 2.0, (x1 + x2) / 2.0);
        let d = format!("M{x1} {y1}C{m} {y1} {m} {y2} {x2} {y2}");
        joints.push(Joint {
            key: l.key.clone(),
            d: d.clone(),
            tag: None,
        });
        picture.wires.push(Wire {
            id: l.key.clone(),
            d,
            paint: Paint::Level(2),
            dash: None,
            plug: None,
            ends: (l.a.clone(), l.b.clone()),
        });
    }
    for (i, tie) in ties.iter().enumerate() {
        joints.push(Joint {
            key: format!("q|{i}"),
            d: String::new(),
            tag: Some(Tag {
                x: x(i) + COL + GAP / 2.0,
                y: 41.0,
                w: GAP - 8.0,
                words: t(tie.words).to_owned(),
                more: String::new(),
                framed: true,
                aria: t("kho.tie_aria").replace("{x}", t(tie.words)),
            }),
        });
    }
    // The words on the joints stay readable whatever is chosen.
    let glow = glow.map(|mut g| {
        g.extend((0..ties.len()).map(|i| format!("q|{i}")));
        g
    });
    Sketch {
        picture,
        joints,
        glow,
    }
}

/// A part of the store in the diagram of the whole.
struct Region {
    key: &'static str,
    title: &'static str,
    x: f64,
    y: f64,
    /// The types of the table "Loại và thuộc tính" it stands for.
    types: &'static [&'static str],
    /// Its main table, whose rows are counted, and what a row is called.
    table: &'static str,
    unit: &'static str,
    level: u8,
    /// Whether that table can be opened to work in.
    opens: bool,
}

#[rustfmt::skip]
const REGIONS: [Region; 13] = [
    Region { key: "chat", title: "kho.box_chat", x: 95.0, y: 50.0, types: &["Tin chat"], table: "chat", unit: "kho.unit_chat", level: 3, opens: false },
    Region { key: "loi", title: "kho.box_faults", x: 385.0, y: 50.0, types: &["Lỗi đã gặp"], table: "loi_don", unit: "kho.unit_faults", level: 3, opens: true },
    Region { key: "tep", title: "kho.box_files", x: 675.0, y: 50.0, types: &["Tệp", "Bản vẽ"], table: "tep", unit: "kho.unit_files", level: 3, opens: false },
    Region { key: "lo", title: "kho.box_holes", x: 965.0, y: 50.0, types: &["Lỗ gần đường bẻ"], table: "lo_gan_be", unit: "kho.unit_holes", level: 3, opens: true },
    Region { key: "kh", title: "kho.companies", x: 95.0, y: 215.0, types: &["Khách", "Khách cấp 1", "Khách cấp 2", "Khách tính giá", "Tên công ty"], table: "khach", unit: "kho.unit_firms", level: 1, opens: true },
    Region { key: "don", title: "kho.box_orders", x: 385.0, y: 215.0, types: &["Đơn", "Đơn gốc"], table: "don", unit: "kho.unit_orders", level: 3, opens: true },
    Region { key: "tam", title: "kho.c_plate", x: 675.0, y: 215.0, types: &["Tấm", "Tấm gia công"], table: "tam", unit: "kho.plate_count", level: 3, opens: true },
    Region { key: "vl", title: "kho.materials", x: 965.0, y: 215.0, types: &["Vật liệu", "Mác", "Nhóm vật liệu", "Bề mặt", "Cách viết", "Chế độ cắt", "Khổ tấm", "Vật liệu và độ dày"], table: "vat_lieu", unit: "kho.unit_materials", level: 1, opens: true },
    Region { key: "be", title: "kho.bend_numbers", x: 1255.0, y: 215.0, types: &["Số bẻ", "Loại bẻ"], table: "be_90", unit: "kho.unit_bends", level: 3, opens: true },
    Region { key: "qc", title: "kho.standards", x: 385.0, y: 380.0, types: &["Quy chuẩn riêng"], table: "quy_chuan", unit: "kho.unit_standards", level: 4, opens: true },
    Region { key: "cd", title: "kho.steps", x: 675.0, y: 380.0, types: &["Công đoạn", "Nhóm công đoạn", "Giới hạn gia công", "Nón", "Pitchi", "Kakumaru"], table: "cong_doan", unit: "kho.unit_steps", level: 1, opens: true },
    Region { key: "gia", title: "kho.box_prices", x: 965.0, y: 380.0, types: &["Giá lấy từ đâu", "Ai cấp vật liệu", "Thành phần tiền", "Quy tắc trên giá một tấm", "Mức hệ số vật liệu", "Cách tính của khách", "Đơn giá", "Hệ số", "Nhấn 1 lần", "Bẻ", "Sara", "Tarô", "Chấm tâm", "Lỗ nhỏ", "Khách cấp, OHTA mua lại", "Vật liệu mua riêng"], table: "", unit: "", level: 1, opens: true },
    Region { key: "kn", title: "kho.dies", x: 1255.0, y: 380.0, types: &["Khuôn nhấn", "Khuôn V", "Khuôn U", "Khuôn E"], table: "khuon", unit: "kho.unit_dies", level: 3, opens: true },
];
const REGION: (f64, f64) = (170.0, 52.0);
type Dot = (f64, f64);

impl Region {
    fn of(ty: &str) -> Option<&'static Region> {
        REGIONS.iter().find(|r| r.types.contains(&ty))
    }

    fn at(key: &str) -> Option<&'static Region> {
        REGIONS.iter().find(|r| r.key == key)
    }

    fn place(&self, facts: &Facts) -> Option<Place> {
        match self.key {
            "gia" => Some(Place::first(Part::Prices)),
            _ if self.opens => place_of_table(self.table, facts),
            _ => None,
        }
    }

    fn count(&self, facts: &Facts) -> Option<u64> {
        let b = facts.levels.iter().find(|b| b.table == self.table)?;
        b.rows
    }
}

/// The relations from one part of the store to another.
#[derive(Debug, Clone, PartialEq)]
struct Flow {
    key: String,
    a: &'static str,
    b: &'static str,
    relations: Vec<Relation>,
}

/// The relations of the store, by where they stand in the diagram.
#[derive(Debug, Clone, PartialEq, Default)]
struct Whole {
    flows: Vec<Flow>,
    /// Those that begin and end in the same part.
    inner: Vec<(&'static str, Relation)>,
    /// Those with an end in no part.
    loose: Vec<Relation>,
}

impl Whole {
    fn of(all: &[Relation]) -> Whole {
        let mut out = Whole::default();
        for r in all {
            let (Some(a), Some(b)) = (Region::of(&r.tu), Region::of(&r.toi)) else {
                out.loose.push(r.clone());
                continue;
            };
            if a.key == b.key {
                out.inner.push((a.key, r.clone()));
                continue;
            }
            let key = format!("{}>{}", a.key, b.key);
            match out.flows.iter_mut().find(|f| f.key == key) {
                Some(f) => f.relations.push(r.clone()),
                None => out.flows.push(Flow {
                    key,
                    a: a.key,
                    b: b.key,
                    relations: vec![r.clone()],
                }),
            }
        }
        out
    }

    fn lit(&self, chosen: &str) -> BTreeSet<String> {
        let mut all = BTreeSet::from([chosen.to_owned()]);
        for f in &self.flows {
            if f.key == chosen || f.a == chosen || f.b == chosen {
                all.extend([f.key.clone(), f.a.to_owned(), f.b.to_owned()]);
            }
        }
        all
    }
}

impl Flow {
    /// Rows joined, and rows that are not.
    fn sums(&self) -> (u64, u64) {
        let sum = |of: fn(&Relation) -> u64| self.relations.iter().map(of).sum();
        (sum(|r| r.noi_duoc), sum(|r| r.chua_noi))
    }

    /// The path, and the ends of the part its words stand on. Two parts joined both ways get two lines
    /// side by side.
    fn path(&self, both: bool) -> Option<(String, [Dot; 2])> {
        let (p, q) = (Region::at(self.a)?, Region::at(self.b)?);
        let (w, h) = REGION;
        if self.key == "kh>gia" {
            // Straight, it would run through other boxes.
            let d = format!(
                "M{} {}V470H{}V{}",
                p.x - 20.0,
                p.y + h / 2.0,
                q.x,
                q.y + h / 2.0 + 3.0
            );
            return Some((d, [(95.0, 470.0), (965.0, 470.0)]));
        }
        let (dx, dy) = (q.x - p.x, q.y - p.y);
        let long = dx.hypot(dy);
        let side = if both { 13.0 } else { 0.0 };
        let (sx, sy) = (-dy / long * side, dx / long * side);
        // From the edge of the box, a little before it at the head of the arrow.
        let edge = |more: f64| {
            let part = |half: f64, d: f64| {
                if d == 0.0 {
                    f64::MAX
                } else {
                    (half + more) / d.abs()
                }
            };
            part(w / 2.0, dx).min(part(h / 2.0, dy))
        };
        let (k1, k2) = (edge(0.0), edge(3.0));
        let (x1, y1) = (p.x + dx * k1 + sx, p.y + dy * k1 + sy);
        let (x2, y2) = (q.x - dx * k2 + sx, q.y - dy * k2 + sy);
        let d = format!("M{x1:.1} {y1:.1}L{x2:.1} {y2:.1}");
        Some((d, [(x1, y1), (x2, y2)]))
    }
}

/// How far along their line the words may stand; the middle comes first.
const ALONG: [f64; 9] = [0.5, 0.42, 0.58, 0.34, 0.66, 0.26, 0.74, 0.18, 0.82];

/// Moves the words of an arrow along its line when they would cover those of another one or a box. The
/// shortest lines have the least room and choose first.
fn spread(joints: &mut [Joint], ends: &[[Dot; 2]]) {
    // The room around the words may lie over the edge of a box, the words may not.
    let mut taken: Vec<[f64; 4]> = (REGIONS.iter())
        .map(|r| [r.x, r.y, REGION.0 - 12.0, REGION.1 - 12.0])
        .collect();
    let long = |i: &usize| {
        let [a, b] = ends[*i];
        (b.0 - a.0).hypot(b.1 - a.1)
    };
    let mut order: Vec<usize> = (0..joints.len()).collect();
    order.sort_by(|i, j| long(i).total_cmp(&long(j)));
    for i in order {
        let Some(g) = joints[i].tag.as_mut() else {
            continue;
        };
        let [a, b] = ends[i];
        let at = |k: f64| {
            let h = g.tall();
            [a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k, g.w, h]
        };
        let free = |p: &[f64; 4]| {
            !(taken.iter()).any(|q| {
                (p[0] - q[0]).abs() < (p[2] + q[2]) / 2.0
                    && (p[1] - q[1]).abs() < (p[3] + q[3]) / 2.0
            })
        };
        let place = (ALONG.iter().map(|k| at(*k))).find(free).unwrap_or(at(0.5));
        (g.x, g.y) = (place[0], place[1]);
        taken.push(place);
    }
}

fn sketch_whole(all: &Whole, facts: &Facts, chosen: Option<&str>) -> Sketch {
    let (w, h) = REGION;
    let mut picture = Picture {
        w: 1350.0,
        h: 495.0,
        ..Picture::default()
    };
    let (mut joints, mut ends) = (vec![], vec![]);
    for f in &all.flows {
        let back = format!("{}>{}", f.b, f.a);
        let both = all.flows.iter().any(|o| o.key == back);
        let Some((d, line)) = f.path(both) else {
            continue;
        };
        ends.push(line);
        let (joined, left) = f.sums();
        // The one named is one that has rows.
        let named = f.relations.iter().find(|r| r.noi_duoc + r.chua_noi > 0);
        let mut words = named.unwrap_or(&f.relations[0]).quan_he.clone();
        if f.relations.len() > 1 {
            words = format!("{words} +{}", f.relations.len() - 1);
        }
        let more = match (joined, left) {
            // The relations of the prices have no rows to count yet.
            (0, 0) => String::new(),
            (n, 0) => thousands(n),
            (n, m) => t("kho.joined_left")
                .replace("{n}", &thousands(n))
                .replace("{m}", &thousands(m)),
        };
        let name = |key: &str| Region::at(key).map_or("", |r| t(r.title));
        let names: Vec<&str> = f.relations.iter().map(|r| r.quan_he.as_str()).collect();
        let long = words.chars().count().max(more.chars().count());
        joints.push(Joint {
            key: f.key.clone(),
            d: d.clone(),
            tag: Some(Tag {
                x: 0.0,
                y: 0.0,
                w: long as f64 * 6.8 + 12.0,
                words,
                more,
                framed: false,
                aria: format!(
                    "{}: {}",
                    t("kho.a_to_b")
                        .replace("{a}", name(f.a))
                        .replace("{b}", name(f.b)),
                    names.join(", ")
                ),
            }),
        });
        picture.wires.push(Wire {
            id: f.key.clone(),
            d,
            paint: Paint::Level(2),
            dash: (left > 0 || joined == 0).then_some("6 5"),
            plug: None,
            ends: (f.a.to_owned(), f.b.to_owned()),
        });
    }
    spread(&mut joints, &ends);
    for r in &REGIONS {
        let links = (all.flows.iter())
            .filter(|f| f.a == r.key || f.b == r.key)
            .count();
        let line = match r.count(facts) {
            Some(n) => format!("{} {}", thousands(n), t(r.unit)),
            None => t("kho.no_table_yet").to_owned(),
        };
        picture.cards.push(Card {
            key: r.key.to_owned(),
            x: r.x - w / 2.0,
            y: r.y - h / 2.0,
            w,
            h,
            rx: 10.0,
            paint: Paint::Level(r.level),
            title: t(r.title).to_owned(),
            aria: format!("{}, {line}, {links} {}", t(r.title), t("kho.links_count")),
            line,
            more: None,
            tag: None,
            dashed: false,
            below: None,
            no: None,
        });
    }
    Sketch {
        picture,
        joints,
        glow: chosen.map(|c| all.lit(c)),
    }
}

/// Drags the frame with the mouse. A press that has moved is taken by the frame, so what it began on
/// gets no click.
const PAN: &str = r#"
const el = document.querySelector('#kho-ban');
let s = null, moved = false;
if (el) {
  el.onpointerdown = e => { moved = false; s = e.pointerType === 'mouse' && e.button === 0 ? [e.clientX, e.clientY, el.scrollLeft, el.scrollTop] : null; };
  el.onpointermove = e => {
    if (!s) return;
    const dx = e.clientX - s[0], dy = e.clientY - s[1];
    if (!el.hasPointerCapture(e.pointerId)) {
      if (Math.abs(dx) + Math.abs(dy) < 6) return;
      el.setPointerCapture(e.pointerId); moved = true;
    }
    el.scrollLeft = s[2] - dx; el.scrollTop = s[3] - dy;
  };
  el.onpointerup = el.onpointercancel = () => { s = null; };
  // Letting go over a box is the end of the drag, not a click on it.
  el.addEventListener('click', e => { if (moved) { moved = false; e.stopPropagation(); } }, true);
}
"#;

/// Below this the words of a diagram cannot be read: it starts no smaller and scrolls.
const READABLE: f64 = 0.62;

/// The frame a diagram is dragged, scrolled and zoomed in. It starts as wide as the frame.
#[component]
fn Board(
    sketch: Sketch,
    label: String,
    chosen: Option<String>,
    on_pick: Callback<Option<String>>,
) -> Element {
    let mut zoom = use_signal(|| None::<f64>);
    let mut size = use_signal(|| (0.0f64, 0.0f64));
    let (w, h) = (sketch.picture.w, sketch.picture.h);
    let wide = match size().0 {
        0.0 => 1.0,
        px => (px / w).min(1.1),
    };
    let first = wide.max(READABLE);
    let now = zoom().unwrap_or(first);
    let to = use_callback(move |z: f64| {
        // What is in the middle of the frame stays there.
        let grown = z / now;
        document::eval(&format!(
            "const el = document.querySelector('#kho-ban');
             if (el) {{
               const x = (el.scrollLeft + el.clientWidth / 2) * {grown} - el.clientWidth / 2;
               const y = (el.scrollTop + el.clientHeight / 2) * {grown} - el.clientHeight / 2;
               requestAnimationFrame(() => {{ el.scrollLeft = x; el.scrollTop = y; }});
             }}"
        ));
        zoom.set(Some(z));
    });
    let whole = sketch.picture.heads.is_empty();
    let fit = clamp_zoom(wide.min(if size().1 > 0.0 { size().1 / h } else { wide }));
    rsx! {
        div { class: "kt-do",
            div {
                id: "kho-ban",
                class: if whole { "kt-ban" } else { "kt-ban kt-cot" },
                style: "height:min(54vh, {h * first + 14.0}px)",
                tabindex: "0",
                role: "group",
                "aria-label": label.clone(),
                onmounted: move |_| {
                    document::eval(PAN);
                },
                onresize: move |e| {
                    if let Ok(s) = e.get_content_box_size()
                        && (s.width, s.height) != size()
                    {
                        size.set((s.width, s.height));
                    }
                },
                onwheel: move |e: WheelEvent| {
                    if e.modifiers().ctrl() {
                        e.prevent_default();
                        let up = e.delta().strip_units().y < 0.0;
                        to.call(clamp_zoom(now * if up { 1.1 } else { 1.0 / 1.1 }));
                    }
                },
                Drawing {
                    picture: sketch.picture,
                    label: label.clone(),
                    chosen,
                    lit: Lit::default(),
                    joints: sketch.joints,
                    glow: sketch.glow,
                    zoom: now,
                    on_pick,
                }
            }
            div { class: "kt-phong",
                button { class: SMALL, r#type: "button", "aria-label": t("canvas.zoom_out"), title: t("canvas.zoom_out"), onclick: move |_| to.call(clamp_zoom(now - ZOOM_STEP)), "−" }
                button { class: SMALL, r#type: "button", "aria-label": "{zoom_percent(now)}%, {t(\"canvas.zoom_reset\")}", title: t("canvas.zoom_reset"), onclick: move |_| to.call(1.0), "{zoom_percent(now)}%" }
                button { class: SMALL, r#type: "button", "aria-label": t("canvas.zoom_in"), title: t("canvas.zoom_in"), onclick: move |_| to.call(clamp_zoom(now + ZOOM_STEP)), "+" }
                button { class: SMALL, r#type: "button", onclick: move |_| to.call(fit), {t("canvas.fit")} }
            }
        }
    }
}

/// `Property`: a thing with what it carries, in groups.
fn tree(title: Element, groups: Vec<(&'static str, Vec<(String, Element)>)>) -> Element {
    rsx! {
        div { class: "kt-tt",
            div { class: "kt-tt-o", {title} }
            ul {
                for (i, (group, all)) in groups.into_iter().enumerate() {
                    li { key: "{i}",
                        p { class: NOTE, {t(group)} }
                        ul {
                            for (j, (name, value)) in all.into_iter().enumerate() {
                                li { key: "{j}",
                                    span { class: "kt-tt-t", {name} }
                                    span { {value} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn said(words: &str) -> Element {
    let words = if words.is_empty() {
        t("kho.no_proof_yet").to_owned()
    } else {
        words.to_owned()
    };
    rsx! { {words} }
}

/// The row of the table "Quan hệ" for a relation.
fn row_of<'a>(rows: &'a Facts, ma: &str) -> Option<&'a Row> {
    (rows.rows(RELATIONS).iter()).find(|r| r.get("ma_id").map(text).as_deref() == Some(ma))
}

/// What a relation is: where its definition is from, how it joins, and what each arrow carries.
fn relation_tree(r: &Relation, rows: &Facts) -> Element {
    let row = row_of(rows, &r.ma);
    let of = |k: &str| row.and_then(|r| r.get(k)).map(text).unwrap_or_default();
    let mut joins = vec![
        (t("kho.how_many"), of("so_luong")),
        (t("kho.the_other_way"), r.chieu_nguoc.clone()),
        (t("kho.kind_of_reason"), r.kieu.clone()),
        (t("kho.lets_infer"), of("suy_ra")),
        (t("kho.lay_tu"), r.lay_tu.clone()),
        (t("kho.no_source"), r.chua_co_nguon.clone()),
    ];
    joins.retain(|(_, v)| !v.is_empty());
    let own: Vec<(String, Element)> = if r.property.is_empty() {
        let words = t("kho.only_two_ends");
        vec![(t("kho.has_none").to_owned(), rsx! { {words} })]
    } else {
        (r.property.iter())
            .map(|p| {
                let must = match p.bat_buoc.as_str() {
                    "Có" => t("kho.must"),
                    "Không" => "",
                    other => other,
                };
                let all = [
                    p.kieu.as_str(),
                    p.don_vi.as_str(),
                    must,
                    p.tinh_trang.as_str(),
                ];
                let all: Vec<&str> = all.into_iter().filter(|s| !s.is_empty()).collect();
                let all = all.join(", ");
                (p.ten.clone(), rsx! { {all} })
            })
            .collect()
    };
    let carried = [
        ("kho.source_of", "kho.carries_source"),
        ("kho.proof", "kho.carries_proof"),
        ("kho.state", "kho.carries_state"),
    ];
    tree(
        rsx! { {dot(Some(2))} {r.ten.clone()} " " span { class: format!("font-normal {NOTE}"), {r.ma.clone()} } },
        vec![
            (
                "kho.origin_of_def",
                vec![(t("kho.proof").to_owned(), said(&of("bang_chung")))],
            ),
            (
                "kho.how_joined",
                (joins.into_iter())
                    .map(|(n, v)| (n.to_owned(), rsx! { {v} }))
                    .collect(),
            ),
            ("kho.own_property", own),
            (
                "kho.each_carries",
                (carried.into_iter())
                    .map(|(n, v)| (t(n).to_owned(), rsx! { {t(v)} }))
                    .collect(),
            ),
        ],
    )
}

/// Why rows of these relations are not joined yet, with the words the store does not know.
fn why_not(all: &[Relation]) -> Element {
    let lines: Vec<String> = (all.iter())
        .flat_map(|r| r.vi_sao.iter().map(move |v| (r, v)))
        .map(|(r, v)| {
            let words: Vec<&str> = v.vi_du.iter().map(|w| w.chu.as_str()).collect();
            let mut line = t("kho.not_joined_why")
                .replace("{x}", &r.ten)
                .replace("{n}", &thousands(v.so))
                .replace("{vi}", &v.vi);
            if !words.is_empty() {
                line = format!("{line}: {}", words.join(", "));
            }
            line
        })
        .collect();
    if lines.is_empty() {
        return rsx! {};
    }
    rsx! {
        ul { class: "kt-ke text-[var(--warn)]", "data-role": "kho-vi-sao",
            for (i, l) in lines.into_iter().enumerate() { li { key: "{i}", class: "break-words", {l} } }
        }
    }
}

/// Relations as rows; the words of one lead to its row in the table.
fn relation_rows(
    all: &[Relation],
    rows: &Facts,
    kho: &Kho,
    facts: &Facts,
    on_go: Callback<Go>,
) -> Element {
    let one = |r: &Relation| {
        let row = row_of(rows, &r.ma);
        let of = |k: &str| row.and_then(|r| r.get(k)).map(text).unwrap_or_default();
        let words = r.quan_he.clone();
        let link = match place_of(&r.ma, kho, facts) {
            Some(to) => {
                rsx! { button { class: "kt-lien", r#type: "button", onclick: move |_| on_go.call(to.clone()), {words} } }
            }
            None => rsx! { {words} },
        };
        let (joined, left) = if r.chua_co_nguon.is_empty() {
            (thousands(r.noi_duoc), thousands(r.chua_noi))
        } else {
            (r.chua_co_nguon.clone(), String::new())
        };
        let (many, infers) = (of("so_luong"), of("suy_ra"));
        vec![
            rsx! { {r.tu.clone()} },
            link,
            rsx! { {r.toi.clone()} },
            rsx! { {many} },
            rsx! { {infers} },
            rsx! { {joined} },
            rsx! { {left} },
        ]
    };
    let names = [
        "kho.c_from",
        "kho.c_relation",
        "kho.c_to",
        "kho.how_many",
        "kho.lets_infer",
        "kho.c_joined",
        "kho.c_left",
    ];
    grid(head(&names), all.iter().map(one).collect())
}

/// The arrow of this row that ends at one of these boxes, and the relation it belongs to.
fn arrow_of<'a>(
    all: &'a Arrows,
    relation: &str,
    ends: [&Cell; 2],
) -> Option<(&'a Branch, &'a Arrow)> {
    let b = all
        .nhanh
        .iter()
        .find(|b| b.ma == relation && !b.is_back())?;
    let is = |a: &&Arrow| {
        (ends.iter()).any(|c| {
            if c.ma.is_empty() {
                a.toi.name() == c.name
            } else {
                a.toi.ma == c.ma
            }
        })
    };
    Some((b, b.muc.iter().find(is)?))
}

/// How many arrows between the same two boxes are asked for and shown in full.
const FULL: usize = 3;

/// The arrow a row of the store makes: its code, its proof, and its own numbers.
fn arrow_tree(
    link: &Link,
    title: String,
    row: &str,
    all: Option<&Arrows>,
    ends: [&Cell; 2],
) -> Element {
    let Some(all) = all else {
        return rsx! { p { class: NOTE, role: "status", {t("plugintab.loading")} } };
    };
    let found = arrow_of(all, link.relation, ends);
    // A kind of die is written in its row: the store has no arrow of its own for it.
    let proof = found
        .map_or(&all.tu.bang_chung, |(_, a)| &a.bang_chung)
        .clone();
    let dong = found.map(|(_, a)| a.dong.clone()).filter(|d| !d.is_empty());
    let code = format!(
        "{} / {}",
        link.relation,
        dong.unwrap_or_else(|| row.to_owned())
    );
    let state = t(if proof.is_empty() {
        "kho.waits_ai"
    } else {
        "kho.has_proof"
    });
    let mut groups = vec![(
        "kho.this_arrow",
        vec![
            (t("kho.code").to_owned(), rsx! { {code} }),
            (
                t("kho.source_of").to_owned(),
                rsx! { IdButton { ma: row.to_owned(), short: true } },
            ),
            (t("kho.proof").to_owned(), said(&proof)),
            (t("kho.state").to_owned(), rsx! { {state} }),
        ],
    )];
    if let Some((b, a)) = found {
        let empty = |n: &String| (n.clone(), rsx! { {t("kho.row_blank")} });
        let own: Vec<(String, Element)> = (b.carried(a).into_iter())
            .map(|(n, v)| (n, rsx! { {v} }))
            .chain(a.chua_co.iter().map(empty))
            .collect();
        if !own.is_empty() {
            groups.push(("kho.own_property", own));
        }
        if let Some(why) = &a.chua_noi {
            groups.push(("kho.c_left", vec![(t("kho.why").to_owned(), said(why))]));
        }
    }
    tree(rsx! { {dot(Some(2))} {title} }, groups)
}

/// The page: which diagram, the diagram, and below it what is chosen.
#[component]
pub(crate) fn Links(
    kho: Option<Kho>,
    facts: Facts,
    rev: u32,
    disabled: bool,
    run: EventHandler<Run>,
    chart: Signal<Chart>,
    on_go: Callback<Go>,
) -> Element {
    let mut chart = chart;
    let this = chart();
    // What the answers before made it ask: the orders of a company, the arrows of a line.
    let mut more: Signal<Vec<Value>> = use_signal(Vec::new);
    let whole = kho.clone().unwrap_or_default();
    let mut firms: Vec<&Company> = (whole.cong_ty.iter())
        .filter(|c| c.so_don > 0 && c.ma_id.is_some())
        .collect();
    firms.sort_by_key(|c| -c.so_don);
    let firm = (firms.iter())
        .find(|c| c.ma_id.as_deref() == Some(&this.firm))
        .or(firms.first())
        .map(|c| (*c).clone());
    let mut asks = vec![query("quan-he", ARROWS, json!({ "hanh_dong": "quan-he" }))];
    for table in [RELATIONS].iter().chain(this.map.tables()) {
        if let Some(b) = facts.table(table) {
            asks.extend(whole_table(table, b.so_dong));
        }
    }
    let of_firm = firm.as_ref().map(|c| format!("dk:{}", c.ten));
    if let Some((key, c)) =
        (of_firm.as_ref().zip(firm.as_ref())).filter(|_| this.map == Map::Orders)
    {
        let a = json!({ "hanh_dong": "ds", "tim": c.ten, "gioi_han": 500, "tu": 0 });
        asks.push(query(key, ORDERS, a));
    }
    asks.extend(more());
    let talk = use_kept_talk(
        asks,
        kho.as_ref(),
        rev,
        disabled,
        run,
        use_callback(|()| {}),
    );
    let data = talk.data.read();
    let rows = Facts::read(&data);
    let relations = answer::<Relations>(&data, "quan-he");
    let (orders, all_orders) = match (&firm, &of_firm) {
        (Some(c), Some(key)) if this.map == Map::Orders => {
            newest(answer::<Orders>(&data, key).as_ref(), c)
        }
        _ => (vec![], 0),
    };
    let columns = columns_of(
        this.map,
        &whole,
        &facts,
        &rows,
        firm.as_ref(),
        &orders,
        &data,
    );
    let loose = Whole::of(relations.as_ref().map_or(&[], |r| &r.quan_he));
    // A choice that is no longer there, after a change of the store, is no choice.
    let chosen = this.chosen.clone().filter(|c| match this.map {
        Map::Whole => Region::at(c).is_some() || loose.flows.iter().any(|f| f.key == *c),
        _ => {
            joint_of(c).is_some()
                || columns.cell(c).is_some()
                || columns.links.iter().any(|l| l.key == *c)
        }
    });
    let line = (chosen.as_ref()).and_then(|c| columns.links.iter().find(|l| l.key == *c));
    let next: Vec<Value> = (orders.iter())
        .map(|o| {
            let a = json!({ "hanh_dong": "xem", "id": o.id });
            query(&format!("don:{}", text(&o.id)), ORDERS, a)
        })
        .chain(
            (line.iter().flat_map(|l| &l.rows))
                .filter(|r| !r.is_empty())
                .take(FULL)
                .map(|r| arrows_of(r)),
        )
        .collect();
    use_effect(use_reactive!(|next| {
        if *more.peek() != next {
            more.set(next);
        }
    }));
    let on_pick = use_callback(move |to: Option<String>| chart.write().chosen = to);
    // Chosen from the lists below: the heading there says what it is now.
    let go_to = use_callback(move |key: String| {
        on_pick.call(Some(key));
        focus("#kho-sd-ten");
    });
    let drop = use_callback(move |()| {
        on_pick.call(None);
        focus("#kho-ban [role=\"button\"]");
    });
    let title = MAPS.iter().find(|m| m.0 == this.map).map_or("", |m| t(m.1));
    let ready = match this.map {
        Map::Whole => relations.is_some(),
        Map::Orders => firm.is_none() || (of_firm.iter()).all(|k| data.contains_key(k)),
        map => {
            kho.is_some()
                && (map.tables().iter())
                    .all(|b| facts.table(b).is_none() || !rows.rows(b).is_empty() || talk.settled)
        }
    };
    let sketch = if this.map == Map::Whole {
        sketch_whole(&loose, &facts, chosen.as_deref())
    } else {
        sketch_columns(this.map, &columns, chosen.as_deref())
    };
    let nothing = this.map != Map::Whole && columns.cells.iter().all(Vec::is_empty);
    rsx! {
        article { class: "kt-bon", "data-role": "kho-so-do", "aria-label": t("kho.map"),
            div { class: "flex flex-wrap items-center gap-2",
                div { class: "flex flex-wrap gap-2", role: "group", "aria-label": t("kho.map_choose"),
                    for (map, name) in MAPS {
                        button {
                            key: "{name}",
                            class: format!("{SMALL} aria-pressed:border-[var(--accent-c)] aria-pressed:text-[var(--accent-c)]"),
                            r#type: "button",
                            "aria-pressed": (map == this.map).to_string(),
                            onclick: move |_| {
                                let mut c = chart.write();
                                (c.map, c.chosen) = (map, None);
                            },
                            {t(name)}
                        }
                    }
                }
                div { class: format!("flex flex-wrap gap-3 [@container(min-width:860px)]:ml-auto {NOTE}"), role: "group", "aria-label": t("kho.colours"),
                    for n in 1..=4u8 {
                        span { key: "{n}", {dot(Some(n))} {level_words(n)} }
                    }
                }
            }
            if this.map == Map::Orders && !firms.is_empty() {
                label { class: "flex flex-wrap items-center gap-2",
                    {t("kho.company")}
                    select {
                        class: format!("{} max-w-[360px]", crate::plugin_kho::BOX),
                        "data-role": "kho-chon-ct",
                        onchange: move |e| {
                            let mut c = chart.write();
                            (c.firm, c.chosen) = (e.value(), None);
                        },
                        for c in firms.iter() {
                            option {
                                key: "{c.ma_id.clone().unwrap_or_default()}",
                                value: c.ma_id.clone().unwrap_or_default(),
                                selected: firm.as_ref().is_some_and(|f| f.ma_id == c.ma_id),
                                "{c.ten} ({c.so_don} {t(\"kho.unit_orders\")})"
                            }
                        }
                    }
                    if all_orders > orders.len() {
                        span { class: NOTE, {t("kho.newest_only").replace("{n}", &orders.len().to_string()).replace("{m}", &thousands(all_orders as u64))} }
                    }
                }
            }
            if !ready && talk.settled {
                Note { words: t("kho.ask_failed"), on_retry: talk.again }
            } else if !ready {
                Note { words: t("plugintab.loading"), loading: true }
            } else if nothing {
                Note { words: t("kho.map_empty") }
            } else {
                Board { key: "{title}{this.firm}", sketch, label: "{t(\"kho.map\")}: {title}", chosen: chosen.clone(), on_pick }
                if this.map == Map::Whole {
                    {below_whole(&loose, relations.as_ref(), chosen.as_deref(), &rows, &whole, &facts, on_go, drop)}
                } else {
                    {below_columns(this.map, &columns, relations.as_ref(), chosen.as_deref(), &data, &rows, &whole, &facts, on_go, go_to, drop)}
                }
            }
        }
    }
}

fn columns_of(
    map: Map,
    kho: &Kho,
    facts: &Facts,
    rows: &Facts,
    firm: Option<&Company>,
    orders: &[Order],
    data: &Answers<String, Value>,
) -> Columns {
    let from = Source { kho, facts, rows };
    let lines = match map {
        Map::Whole => return Columns::default(),
        Map::Surfaces => from.surfaces(),
        Map::Cutting => from.cutting(),
        Map::Dies => from.dies(),
        Map::Prices => from.prices(),
        Map::Standards => from.standards(),
        Map::Orders => {
            let detail = |o: &Order| answer::<Detail>(data, &format!("don:{}", text(&o.id)));
            let all: Vec<_> = orders.iter().map(|o| (o.clone(), detail(o))).collect();
            firm.map(|c| from.orders(c, &all)).unwrap_or_default()
        }
    };
    Columns::of(&lines, map.columns().0.len())
}

/// The heading of what is chosen, with what can be done with it.
fn chosen_head(title: Element, buttons: Element, drop: Callback<()>) -> Element {
    rsx! {
        header { class: "flex flex-wrap items-center gap-2",
            h2 { id: "kho-sd-ten", class: "mr-2 text-lg font-semibold [overflow-wrap:anywhere]", tabindex: "-1", {title} }
            {buttons}
            button { class: SMALL, r#type: "button", "data-role": "kho-bo-chon", onclick: move |_| drop.call(()), {t("kho.unchoose")} }
        }
    }
}

fn open_button(words: &'static str, to: Option<Go>, on_go: Callback<Go>) -> Element {
    let Some(to) = to else { return rsx! {} };
    rsx! { button { class: SMALL, r#type: "button", "data-role": "kho-mo-muc", onclick: move |_| on_go.call(to.clone()), {t(words)} } }
}

#[allow(clippy::too_many_arguments)]
fn below_whole(
    all: &Whole,
    relations: Option<&Relations>,
    chosen: Option<&str>,
    rows: &Facts,
    kho: &Kho,
    facts: &Facts,
    on_go: Callback<Go>,
    drop: Callback<()>,
) -> Element {
    let table = |some: &[Relation]| relation_rows(some, rows, kho, facts, on_go);
    let names = |some: &[Relation]| {
        let names: Vec<&str> = some.iter().map(|r| r.ten.as_str()).collect();
        names.join("; ")
    };
    let outside = relations.map_or(&[][..], |r| &r.ngoai_bang);
    let body = if let Some(f) = chosen.and_then(|c| all.flows.iter().find(|f| f.key == c)) {
        let name = |key: &str| Region::at(key).map_or("", |r| t(r.title));
        let title = (t("kho.a_to_b").replace("{a}", name(f.a))).replace("{b}", name(f.b));
        rsx! {
            {chosen_head(rsx! { {dot(Some(2))} {title} }, rsx! {}, drop)}
            {table(&f.relations)}
            {why_not(&f.relations)}
            div { class: "kt-tt-hang",
                for r in f.relations.iter() {
                    div { key: "{r.ma}", {relation_tree(r, rows)} }
                }
            }
        }
    } else if let Some(r) = chosen.and_then(Region::at) {
        let outer: Vec<Relation> = (all.flows.iter())
            .filter(|f| f.a == r.key || f.b == r.key)
            .flat_map(|f| f.relations.clone())
            .collect();
        let inner: Vec<Relation> = (all.inner.iter())
            .filter(|i| i.0 == r.key)
            .map(|i| i.1.clone())
            .collect();
        let to = r.place(facts).map(|p| (p, None));
        rsx! {
            {chosen_head(rsx! { {dot(Some(r.level))} {t(r.title)} }, open_button("kho.open_part", to, on_go), drop)}
            h3 { class: "text-xs font-semibold", {t("kho.joined_to_others").replace("{n}", &outer.len().to_string())} }
            {table(&outer)}
            if !inner.is_empty() {
                h3 { class: "text-xs font-semibold", {t("kho.inside_x").replace("{x}", t(r.title)).replace("{n}", &inner.len().to_string())} }
                {table(&inner)}
            }
            {why_not(&[outer, inner].concat())}
        }
    } else {
        rsx! {
            p { class: NOTE, {t("kho.map_hint_whole")} }
            p { class: NOTE, {t("kho.map_hint_dashes")} }
            p { class: NOTE, {t("kho.map_hint_all")} }
        }
    };
    rsx! {
        if !all.loose.is_empty() {
            p { class: "break-words text-[var(--warn)]", "data-role": "kho-chua-cho", {t("kho.map_loose")} " " {names(&all.loose)} }
        }
        section { class: "flex flex-col gap-3", "data-role": "kho-so-do-ct", {body} }
        if chosen.is_none() && !outside.is_empty() {
            p { class: NOTE, {t("kho.map_outside")} " " {outside.iter().map(|r| format!("{} ({})", r.ten, thousands(r.noi_duoc))).collect::<Vec<_>>().join("; ")} }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn below_columns(
    map: Map,
    all: &Columns,
    relations: Option<&Relations>,
    chosen: Option<&str>,
    data: &Answers<String, Value>,
    rows: &Facts,
    kho: &Kho,
    facts: &Facts,
    on_go: Callback<Go>,
    go_to: Callback<String>,
    drop: Callback<()>,
) -> Element {
    let (heads, ties) = map.columns();
    let relation = |ma: &str| (relations?.quan_he.iter()).find(|r| r.ma == ma);
    let entry = |c: &Cell| {
        let end = End {
            ma: c.ma.clone(),
            ten: c.name.clone(),
            ..End::default()
        };
        entry_link(&end, kho, facts, on_go)
    };
    let later: Vec<&str> = (ties.iter().flat_map(|t| t.relations))
        .filter_map(|ma| relation(ma))
        .map(|r| r.chua_co_nguon.as_str())
        .filter(|s| !s.is_empty())
        .collect();
    let body = if let Some((i, tie)) = chosen
        .and_then(joint_of)
        .and_then(|i| Some((i, ties.get(i)?)))
    {
        let own: Vec<&Relation> = tie.relations.iter().filter_map(|ma| relation(ma)).collect();
        let title = if own.is_empty() {
            t(tie.words).to_owned()
        } else {
            let names: Vec<&str> = own.iter().map(|r| r.ten.as_str()).collect();
            names.join("; ")
        };
        let lines = all.links.iter().filter(|l| l.at == i).count();
        rsx! {
            {chosen_head(rsx! { {dot(Some(2))} {title} }, if let [one] = own.as_slice() { open_button("kho.open_relation", place_of(&one.ma, kho, facts), on_go) } else { rsx! {} }, drop)}
            p { class: NOTE, {t("kho.lines_here").replace("{n}", &thousands(lines as u64))} }
            if tie.relations.is_empty() {
                p { {t("kho.not_written").replace("{x}", t(tie.from))} }
            } else if own.is_empty() {
                p { {t("kho.relation_gone")} }
            }
            div { class: "kt-tt-hang",
                for r in own { div { key: "{r.ma}", {relation_tree(r, rows)} } }
            }
        }
    } else if let Some(l) = chosen.and_then(|c| all.links.iter().find(|l| l.key == c)) {
        let (Some((_, a)), Some((_, b))) = (all.cell(&l.a), all.cell(&l.b)) else {
            return rsx! {};
        };
        let tie = &ties[l.at];
        let title = format!("{}, {} {}", a.name, t(tie.words), b.name);
        let written = !l.relation.is_empty();
        let see = {
            let key = format!("q|{}", l.at);
            rsx! { button { class: SMALL, r#type: "button", onclick: move |_| go_to.call(key.clone()), {t("kho.see_relation")} } }
        };
        rsx! {
            {chosen_head(rsx! { {dot(Some(2))} {title.clone()} }, if written { see } else { rsx! {} }, drop)}
            div { class: "kt-hang", div { {entry(a)} } div { {entry(b)} } }
            if !written {
                p { {t("kho.not_written").replace("{x}", t(tie.from))} }
            } else {
                p { class: NOTE,
                    if l.rows.len() > 1 {
                        {t("kho.many_arrows").replace("{n}", &thousands(l.rows.len() as u64))}
                    } else {
                        {t("kho.one_arrow")}
                    }
                }
                div { class: "kt-tt-hang",
                    for r in l.rows.iter().take(FULL) {
                        div { key: "{r}", {arrow_tree(l, title.clone(), r, answer::<Arrows>(data, &format!("di:{r}")).as_ref(), [a, b])} }
                    }
                }
                if l.rows.len() > FULL {
                    details {
                        summary { class: format!("cursor-pointer {NOTE}"), {t("kho.more_arrows").replace("{n}", &(l.rows.len() - FULL).to_string())} }
                        div { class: "mt-2 flex flex-wrap gap-2",
                            for r in l.rows.iter().skip(FULL) { IdButton { key: "{r}", ma: r.clone(), short: true } }
                        }
                    }
                }
            }
        }
    } else if let Some((key, (col, c))) = chosen.and_then(|k| Some((k, all.cell(k)?))) {
        let lit = all.lit(key);
        let lists = (all.cells.iter().enumerate()).filter(|(i, _)| *i != col).map(|(i, cells)| {
            let own: Vec<&(String, Cell)> = cells.iter().filter(|c| lit.contains(&c.0)).collect();
            let near = i.abs_diff(col) == 1;
            rsx! {
                if !own.is_empty() {
                    div { key: "{i}", class: "flex flex-col gap-1",
                        p { class: NOTE, "{t(heads[i].0)} ({thousands(own.len() as u64)})" }
                        div { class: "kt-hang",
                            for (k, o) in own {
                                div { key: "{k}", class: "flex items-center gap-1.5",
                                    {entry(o)}
                                    if near {
                                        {
                                            let line = if i > col { format!("e|{key}>{k}") } else { format!("e|{k}>{key}") };
                                            let label = t("kho.property_between").replace("{a}", &c.name).replace("{b}", &o.name);
                                            rsx! { button { class: SMALL, r#type: "button", "data-role": "kho-property", "aria-label": label, onclick: move |_| go_to.call(line.clone()), {t("kho.property")} } }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
        rsx! {
            {chosen_head(rsx! { {dot(Some(heads[col].1))} {c.name.clone()} }, open_button("kho.open_part", place_of(&c.ma, kho, facts), on_go), drop)}
            IdButton { ma: c.ma.clone() }
            if c.ma.is_empty() {
                p { class: "text-[var(--warn)]", {t("kho.not_listed_long")} }
            }
            for e in lists { {e} }
        }
    } else {
        rsx! {
            p { class: NOTE, {t("kho.map_hint_columns")} }
            p { class: NOTE, {t("kho.map_hint_tables")} }
        }
    };
    let shown = all.drawn(chosen, MOST);
    let left = (heads.iter().zip(&all.cells)).filter_map(|((title, _), cells)| {
        let rest: Vec<&(String, Cell)> = (cells.iter())
            .filter(|c| !shown.contains(c.0.as_str()))
            .collect();
        (!rest.is_empty()).then_some((*title, rest))
    });
    rsx! {
        for (title, rest) in left {
            details { key: "{title}", "data-role": "kho-chua-ve",
                summary { class: "cursor-pointer text-[var(--warn)]", {t("kho.not_drawn").replace("{x}", t(title)).replace("{n}", &thousands(rest.len() as u64))} }
                div { class: "kt-hang mt-2",
                    for (k, c) in rest {
                        {
                            let k = k.clone();
                            rsx! { button { key: "{k}", class: "kt-lien", r#type: "button", onclick: move |_| go_to.call(k.clone()), {c.name.clone()} } }
                        }
                    }
                }
            }
        }
        for (i, s) in later.into_iter().enumerate() {
            p { key: "{i}", class: "break-words text-[var(--warn)]", "data-role": "kho-ve-sau", {s} }
        }
        section { class: "flex flex-col gap-3", "data-role": "kho-so-do-ct", {body} }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::a11y::assert_controls_named;
    use crate::plugin_kho_cap::tests::{coded, firms};

    fn relation(ma: u32, tu: &str, quan_he: &str, toi: &str, joined: u64, left: u64) -> Relation {
        Relation {
            ma: format!("Q-QH-{ma:04}"),
            ten: format!("{tu} {quan_he} {toi}"),
            tu: tu.into(),
            quan_he: quan_he.into(),
            toi: toi.into(),
            noi_duoc: joined,
            chua_noi: left,
            ..Relation::default()
        }
    }

    fn relations() -> Vec<Relation> {
        let mut all = vec![
            relation(1, "Vật liệu", "thuộc mác", "Mác", 12, 0),
            relation(5, "Vật liệu", "cắt bằng", "Chế độ cắt", 11, 0),
            relation(11, "Tấm", "làm từ", "Vật liệu", 108, 53),
            relation(39, "Đơn", "đặt bởi", "Khách cấp 1", 46, 0),
            relation(40, "Đơn", "làm cho", "Khách cấp 2", 0, 0),
            relation(41, "Tấm", "thuộc đơn", "Đơn", 161, 0),
            relation(20, "Khách", "tính giá theo", "Cách tính của khách", 0, 0),
        ];
        all[6].chua_co_nguon = "Giá: làm ở phần Giá".into();
        all[2].vi_sao = serde_json::from_value(json!([
            { "vi": "Kho không có tên này ở Vật liệu", "so": 53, "vi_du": [{ "chu": "SUS304", "so_dong": 53 }] }]))
        .unwrap();
        all
    }

    /// KN 17: every relation of the table is on one arrow, inside one part, or said to have no
    /// place; the numbers are theirs, and the diagram follows the table both ways.
    #[test]
    fn kn_17_every_relation_has_one_place_and_the_diagram_follows_the_table() {
        let facts = Facts::read(&coded());
        let held = |w: &Whole| {
            let on: usize = w.flows.iter().map(|f| f.relations.len()).sum();
            on + w.inner.len() + w.loose.len()
        };
        let all = relations();
        let before = Whole::of(&all);
        assert_eq!(held(&before), all.len());
        assert_eq!((before.flows.len(), before.inner.len()), (4, 2));
        assert!(before.loose.is_empty());
        let s = sketch_whole(&before, &facts, None);
        assert_eq!((s.picture.cards.len(), s.picture.wires.len()), (13, 4));
        let tag = |s: &Sketch, key: &str| {
            let j = s.joints.iter().find(|j| j.key == key).unwrap();
            let g = j.tag.clone().unwrap();
            (g.words, g.more, g.aria)
        };
        let own = |a: &str, b: &str, c: &str| (a.to_owned(), b.to_owned(), c.to_owned());
        assert_eq!(
            tag(&s, "tam>vl"),
            own("làm từ", "108 nối, 53 chưa", "Tấm tới Vật liệu: làm từ")
        );
        assert_eq!(
            tag(&s, "don>kh"),
            own(
                "đặt bởi +1",
                "46",
                "Đơn tới Công ty khách: đặt bởi, làm cho"
            )
        );
        let dashed = |s: &Sketch, id: &str| {
            let w = s.picture.wires.iter().find(|w| w.id == id).unwrap();
            w.dash.is_some()
        };
        assert!(dashed(&s, "tam>vl") && dashed(&s, "kh>gia"));
        assert!(!dashed(&s, "don>kh") && !dashed(&s, "tam>don"));

        let mut more = all.clone();
        more.push(relation(50, "Tin chat", "nói tới", "Tấm", 7, 1));
        more.push(relation(51, "Máy", "chạy", "Tấm", 1, 0));
        let after = Whole::of(&more);
        assert_eq!(held(&after), all.len() + 2);
        assert_eq!(after.loose[0].ten, "Máy chạy Tấm");
        let s = sketch_whole(&after, &facts, None);
        assert_eq!(tag(&s, "chat>tam").1, "7 nối, 1 chưa");
        more.truncate(all.len());
        assert_eq!(Whole::of(&more), before);

        // Only what touches the chosen part stays bright.
        let lit = before.lit("vl");
        let want = ["tam", "tam>vl", "vl"].map(str::to_owned);
        assert_eq!(lit, BTreeSet::from(want));
    }

    /// "nói tới" runs from the messages to the plates, across "gặp ở" from the errors to the orders: both
    /// middles are the same point.
    #[test]
    fn the_words_of_two_crossing_arrows_do_not_cover_each_other() {
        let mut all = relations();
        all.push(relation(50, "Tin chat", "nói tới", "Tấm", 7, 1));
        all.push(relation(52, "Lỗi đã gặp", "gặp ở", "Đơn", 212, 30));
        let s = sketch_whole(&Whole::of(&all), &Facts::read(&coded()), None);
        let mut boxes: Vec<(String, [f64; 4])> = (s.picture.cards.iter())
            .map(|c| {
                (
                    c.key.clone(),
                    [c.x + c.w / 2.0, c.y + c.h / 2.0, c.w - 12.0, c.h - 12.0],
                )
            })
            .collect();
        for j in &s.joints {
            let g = j.tag.as_ref().unwrap();
            boxes.push((j.key.clone(), [g.x, g.y, g.w, g.tall()]));
        }
        for (i, (a, p)) in boxes.iter().enumerate() {
            for (b, q) in &boxes[i + 1..] {
                let apart = (p[0] - q[0]).abs() >= (p[2] + q[2]) / 2.0
                    || (p[1] - q[1]).abs() >= (p[3] + q[3]) / 2.0;
                assert!(apart, "{a} {b}: {p:?} {q:?}");
            }
        }
        // Moved along its own line, not off it.
        let g = |key: &str| {
            let j = s.joints.iter().find(|j| j.key == key).unwrap();
            j.tag.clone().unwrap()
        };
        assert_eq!((g("loi>don").x, g("loi>don").y.round()), (385.0, 131.0));
        let (x, y) = (g("chat>tam").x, g("chat>tam").y);
        assert!((x - 385.0).abs() > 40.0, "{x}");
        let on_line = 50.0 + (x - 95.0) * (215.0 - 50.0) / (675.0 - 95.0);
        assert!((y - on_line).abs() < 0.5, "{y} {on_line}");
    }

    #[test]
    fn every_type_stands_in_one_part_and_the_parts_do_not_touch() {
        let all: Vec<&str> = REGIONS.iter().flat_map(|r| r.types).copied().collect();
        let once: BTreeSet<&str> = all.iter().copied().collect();
        assert_eq!(all.len(), once.len());
        for (i, a) in REGIONS.iter().enumerate() {
            for b in &REGIONS[i + 1..] {
                let apart =
                    (a.x - b.x).abs() > REGION.0 + 40.0 || (a.y - b.y).abs() > REGION.1 + 40.0;
                assert!(apart, "{} {}", a.key, b.key);
            }
        }
        let facts = Facts::read(&coded());
        for r in &REGIONS {
            let to = r.place(&facts);
            assert_eq!(
                to.is_some(),
                !["chat", "tep", "lo"].contains(&r.key),
                "{}",
                r.key
            );
        }
    }

    fn rows() -> Facts {
        let mut all = coded();
        let page = |v: Value| json!({ "dong": v });
        let bend = |i: u32, kind: &str, die: &str| json!({ "ma_id": format!("D-BE-{i:04}"), "loai": kind, "khuon": die });
        for (table, v) in [
            ("be_mat", json!([{ "ma_id": "T-BM-0001", "ten": "2B" }])),
            (
                "khuon",
                json!([
                { "ma_id": "D-KN-0001", "ten": "V8", "kieu": "V" }, { "ma_id": "D-KN-0002", "ten": "U40", "kieu": "U" },
                { "ma_id": "D-KN-0003", "ten": "V99", "kieu": "V" }]),
            ),
            (
                "be_90",
                json!([
                    bend(1, "SUS", "V8"),
                    bend(2, "SUS", "V8"),
                    bend(3, "SUS", "U40"),
                    bend(4, "AL", "V8")
                ]),
            ),
            (
                "ten_phu",
                json!([
                { "ma_id": "T-TP-0003", "loai": "Nhóm vật liệu", "ten": "Inox" }, { "ma_id": "T-TP-0004", "loai": "Mác", "ten": "SUS304" },
                { "ma_id": "T-TP-0005", "loai": "Kiểu khuôn", "ten": "V" }, { "ma_id": "T-TP-0006", "loai": "Loại bẻ", "ten": "SUS" }]),
            ),
            (
                "cong_doan",
                json!([
                { "ma_id": "T-CD-0001", "ten": "Bẻ", "nhom": "Tạo hình" }, { "ma_id": "T-CD-0002", "ten": "Khoan", "nhom": "Lỗ" },
                { "ma_id": "T-CD-0003", "ten": "Taro", "nhom": "Lỗ" }, { "ma_id": "T-CD-0004", "ten": "Đóng gói" }]),
            ),
        ] {
            all.insert(format!("rows:{table}:0"), page(v));
        }
        Facts::read(&all)
    }

    fn store() -> Kho {
        let mut kho = firms();
        kho.vat_lieu[0].be_mat = Some("2B".into());
        kho.vat_lieu[0].che_do_cat = Some("Z1".into());
        kho.vat_lieu[1].be_mat = Some("縞板".into());
        kho.cong_ty[0].quy_chuan[0].cong_doan = Some("Bẻ".into());
        kho
    }

    fn columns(map: Map) -> Columns {
        let (kho, rows) = (store(), rows());
        columns_of(map, &kho, &rows, &rows, None, &[], &Answers::new())
    }

    /// The names in each column of the diagram of the prices.
    pub(crate) fn price_columns(data: &serde_json::Map<String, Value>) -> Vec<Vec<String>> {
        let facts = Facts::read(data);
        let c = columns_of(
            Map::Prices,
            &store(),
            &facts,
            &facts,
            None,
            &[],
            &Answers::new(),
        );
        (c.cells.iter())
            .map(|all| all.iter().map(|b| b.1.name.clone()).collect())
            .collect()
    }

    fn sizes(c: &Columns) -> (Vec<usize>, usize) {
        (c.cells.iter().map(Vec::len).collect(), c.links.len())
    }

    /// KN 37: the boxes of each column and the lines between them are those of the tables.
    #[test]
    fn kn_37_boxes_and_lines_are_the_direct_count_of_the_tables() {
        // Two groups, two grades, two materials, two surfaces.
        assert_eq!(sizes(&columns(Map::Surfaces)), (vec![2, 2, 2, 2], 6));
        // One material has no cutting setting.
        assert_eq!(sizes(&columns(Map::Cutting)), (vec![2, 2, 1], 3));
        // SUS304 and SPHC; SUS, AL and SS; three dies; V and U. A grade of no bends, and a die of none.
        let dies = columns(Map::Dies);
        assert_eq!(sizes(&dies), (vec![2, 3, 3, 2], 2 + 3 + 3));
        let twice = dies.links.iter().find(|l| l.rows.len() == 2).unwrap();
        assert_eq!(twice.rows, ["D-BE-0001", "D-BE-0002"]);
        assert_eq!(twice.relation, "Q-QH-0012");
        assert_eq!(sizes(&columns(Map::Prices)), (vec![2, 4, 0, 0], 3));
        assert_eq!(sizes(&columns(Map::Standards)), (vec![2, 2, 1], 3));
        // Names the store does not have are dashed.
        let s = sketch_columns(Map::Surfaces, &columns(Map::Surfaces), None);
        let dashed: Vec<&str> = (s.picture.cards.iter())
            .filter(|c| c.dashed)
            .map(|c| c.title.as_str())
            .collect();
        assert_eq!(dashed, ["Thép", "SPHC", "縞板"]);
        assert_eq!(s.picture.heads[2].text, "Vật liệu (2)");
    }

    #[test]
    fn the_orders_of_a_company_are_the_newest_and_its_plates_are_joined_to_materials() {
        let kho = store();
        let firm = &kho.cong_ty[0];
        let order = |i: usize, khach: &str| json!({ "id": i, "ma_id": format!("D-DON-{i:04}"), "ma": format!("9{i:05}"), "khach": khach });
        let mut some: Vec<Value> = (0..40).rev().map(|i| order(i, "Khách A › Cuối")).collect();
        some.insert(3, order(77, "Khách A khác"));
        let all: Orders = serde_json::from_value(json!({ "tong": 41, "don": some })).unwrap();
        let (own, count) = newest(Some(&all), firm);
        assert_eq!((own.len(), count), (NEWEST, 40));
        assert_eq!(own[0].ma, "900039");
        assert!(own.iter().all(|o| o.ma != "900077"));

        let mut data = Answers::new();
        let plates = json!([{ "ten": "A1", "vat_lieu": "SUS304-2B" }, { "ten": "A2", "vat_lieu": "Lạ" }, { "ten": "A3", "vat_lieu": null }]);
        data.insert(
            "don:39".into(),
            json!({ "don": order(39, "Khách A"), "tam": plates }),
        );
        let rows = rows();
        let c = columns_of(
            Map::Orders,
            &kho,
            &rows,
            &rows,
            Some(firm),
            &own[..2],
            &data,
        );
        assert_eq!(sizes(&c), (vec![1, 2, 3, 2], 2 + 3 + 2));
        assert_eq!(c.cells[3][0].1.ma, "T-VL-0001");
        assert_eq!(c.cells[2][0].1.name, "900039, tấm A1");
        assert_eq!(c.cells[2][0].1.ma, "D-TAM-39-A1");
    }

    /// Every box, line and joint can be chosen, by its name where it has one.
    #[test]
    fn kn_37_all_of_it_can_be_chosen_and_what_is_chosen_stays_bright() {
        let all = columns(Map::Dies);
        let s = sketch_columns(Map::Dies, &all, None);
        assert_eq!(s.joints.len(), all.links.len() + 3);
        for w in &s.picture.wires {
            assert!(s.joints.iter().any(|j| j.key == w.id && j.d == w.d));
        }
        // A die lights the kinds bent on it and their grades, and its own shape.
        let lit = all.lit("2|D-KN-0002");
        let boxes: Vec<&str> = (all.cells.iter().flatten())
            .filter(|c| lit.contains(&c.0))
            .map(|c| c.1.name.as_str())
            .collect();
        assert_eq!(boxes, ["SUS304", "SUS", "U40", "U"]);
        // A line lights itself and the rows through it, a joint every line of it.
        let line = all.links.iter().find(|l| l.b == "2|D-KN-0002").unwrap();
        assert!(all.lit(&line.key).contains("3|U"));
        let joint = all.lit("q|0");
        let of_joint = all.links.iter().filter(|l| l.at == 0);
        assert!(of_joint.into_iter().all(|l| joint.contains(&l.key)));
    }

    #[test]
    fn a_long_column_is_cut_and_the_chosen_name_is_always_drawn() {
        let mut kho = store();
        kho.vat_lieu = (0..100)
            .map(|i| {
                let v = json!({ "ma_id": format!("T-VL-{i:04}"), "ten": format!("VL {i}"), "mac": format!("M{}", i / 10), "ho": "Inox" });
                serde_json::from_value(v).unwrap()
            })
            .collect();
        let rows = rows();
        let all = columns_of(
            Map::Surfaces,
            &kho,
            &rows,
            &rows,
            None,
            &[],
            &Answers::new(),
        );
        assert_eq!(all.cells[2].len(), 100);
        let s = sketch_columns(Map::Surfaces, &all, None);
        assert_eq!(s.picture.heads[2].text, "Vật liệu (vẽ 40 trong 100)");
        let drawn = |s: &Sketch, key: &str| s.picture.cards.iter().any(|c| c.key == key);
        assert!(drawn(&s, "2|T-VL-0000") && !drawn(&s, "2|T-VL-0099"));
        let s = sketch_columns(Map::Surfaces, &all, Some("2|T-VL-0099"));
        assert!(drawn(&s, "2|T-VL-0099"));
        assert_eq!(
            s.picture
                .cards
                .iter()
                .filter(|c| c.key.starts_with("2|"))
                .count(),
            40
        );
        // A box holds twenty letters, or ten that are twice as wide.
        assert_eq!(
            fitted("株式会社アルファ工業第二", 20),
            "株式会社アルファ工業…"
        );
        assert_eq!(fitted("SUS304 2B", 20), "SUS304 2B");
    }

    fn drawn(root: fn() -> Element) -> String {
        let mut dom = VirtualDom::new(root);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    fn below(map: Map, chosen: &str) -> String {
        #[component]
        fn Draw(map: Map, chosen: String) -> Element {
            let on_go = use_callback(|_: Go| {});
            let go_to = use_callback(|_: String| {});
            let drop = use_callback(|()| {});
            let (kho, rows, all) = (store(), rows(), columns(map));
            let relations = Relations {
                quan_he: vec![
                    relation(12, "Số bẻ", "bẻ bằng", "Khuôn nhấn", 4, 0),
                    relation(26, "Thành phần tiền", "tính cho", "Công đoạn", 0, 0),
                ],
                ..Relations::default()
            };
            let mut relations = relations;
            relations.quan_he[1].chua_co_nguon = "Giá: làm ở phần Giá".into();
            relations.quan_he[0].property = serde_json::from_value(json!([
                { "ten": "Denta bẻ", "kieu": "Số", "don_vi": "mm", "bat_buoc": "Có" }]))
            .unwrap();
            let mut data = Answers::new();
            data.insert("di:D-BE-0001".into(), json!({
                "tu": { "ma": "D-BE-0001", "ten": "SUS · 1 · V8" },
                "nhanh": [{ "ma": "Q-QH-0012", "chieu": "xuôi", "don_vi": { "Denta bẻ": "mm" }, "tong": 1, "muc": [{
                    "toi": { "ma": "D-KN-0001", "ten": "V8" }, "dong": "D-BE-0001", "bang_chung": "Bảng thử, dòng 9",
                    "property": { "Denta bẻ": 1.6 }, "chua_co": ["Z nhỏ nhất"] }] }] }));
            let chosen = Some(chosen.as_str()).filter(|c| !c.is_empty());
            below_columns(
                map,
                &all,
                Some(&relations),
                chosen,
                &data,
                &rows,
                &kho,
                &rows,
                on_go,
                go_to,
                drop,
            )
        }
        let props = DrawProps {
            map,
            chosen: chosen.to_owned(),
        };
        let mut dom = VirtualDom::new_with_props(Draw, props);
        dom.rebuild_in_place();
        let h = dioxus_ssr::render(&dom);
        assert_controls_named(&h);
        h
    }

    fn holds(h: &str, all: &[&str]) {
        for words in all {
            assert!(h.contains(words), "{words}: {h}");
        }
    }

    /// Article 4.16: what a box, a line or the words on a joint carry stands below the diagram.
    #[test]
    fn the_property_of_what_is_chosen_stands_below_the_diagram() {
        let line = "e|1|T-TP-0006>2|D-KN-0001";
        let h = below(Map::Dies, line);
        holds(
            &h,
            &[
                "SUS, bẻ bằng khuôn V8",
                "Giữa hai ô này có 2 dòng dữ kiện",
                "Q-QH-0012 / D-BE-0001",
                "Bảng thử, dòng 9",
                "1.6 mm",
                "Z nhỏ nhất",
                t("kho.row_blank"),
                t("kho.see_relation"),
            ],
        );
        // The answer about the second row is on its way.
        holds(&h, &[t("plugintab.loading")]);
        let h = below(Map::Dies, "q|1");
        holds(
            &h,
            &[
                "Số bẻ bẻ bằng Khuôn nhấn",
                "Số, mm, bắt buộc",
                t("kho.each_carries"),
                t("kho.open_relation"),
            ],
        );
        let h = below(Map::Dies, "2|D-KN-0001");
        holds(&h, &["Loại bẻ (2)", "Property của mũi tên giữa V8 và SUS"]);
        assert!(!h.contains("giữa V8 và SUS304"), "{h}");
        let h = below(Map::Cutting, "q|0");
        holds(
            &h,
            &["Không phải quan hệ ghi sẵn. Kho suy ra từ: Vật liệu thuộc mác"],
        );
        // The prices come later, and the diagram says so.
        let h = below(Map::Prices, "");
        holds(&h, &["Giá: làm ở phần Giá", t("kho.map_hint_columns")]);
    }

    #[test]
    fn the_arrow_of_a_part_shows_its_relations_and_why_rows_are_left() {
        fn arrow() -> Element {
            let on_go = use_callback(|_: Go| {});
            let drop = use_callback(|()| {});
            let (kho, rows) = (store(), rows());
            let all = Whole::of(&relations());
            below_whole(&all, None, Some("tam>vl"), &rows, &kho, &rows, on_go, drop)
        }
        fn part() -> Element {
            let on_go = use_callback(|_: Go| {});
            let drop = use_callback(|()| {});
            let (kho, rows) = (store(), rows());
            let all = Whole::of(&relations());
            below_whole(&all, None, Some("vl"), &rows, &kho, &rows, on_go, drop)
        }
        let h = drawn(arrow);
        holds(
            &h,
            &[
                "Tấm tới Vật liệu",
                "53 dòng chưa nối được vì Kho không có tên này ở Vật liệu: SUS304",
                t("kho.only_two_ends"),
            ],
        );
        let h = drawn(part);
        holds(
            &h,
            &[
                "Nối với phần khác (1)",
                "Bên trong Vật liệu (2)",
                t("kho.open_part"),
            ],
        );
    }

    /// KN 41: the diagram stands in a frame with its size in percent and a way to see all of it.
    #[test]
    fn kn_41_the_frame_has_its_zoom_and_the_drawing_is_named() {
        fn draw() -> Element {
            let on_pick = use_callback(|_: Option<String>| {});
            let sketch = sketch_whole(&Whole::of(&relations()), &rows(), Some("tam>vl"));
            rsx! { Board { sketch, label: "Sơ đồ thử", chosen: "tam>vl".to_owned(), on_pick } }
        }
        let h = drawn(draw);
        holds(
            &h,
            &[
                t("canvas.zoom_in"),
                t("canvas.zoom_out"),
                t("canvas.fit"),
                "100%",
            ],
        );
        // Thirteen parts and four arrows, all buttons; one is chosen.
        assert_eq!(h.matches("role=\"button\"").count(), 17, "{h}");
        assert_eq!(h.matches("aria-pressed=\"true\"").count(), 1, "{h}");
        assert!(h.contains("var(--kt-c1)") && h.contains("qt-m-k2"), "{h}");
    }
}

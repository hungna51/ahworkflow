//! G14 v2 A3: the data table of the Orders tab (`view: "bang_don"`) and the answer to a saved-view
//! command (`view: "che_do_xem_ds"`), as the plugin contract `docs/specs/G14-v2/hop-dong.md` says.
//! Group, sort and filter are a [`Query`] the plugin runs on SharePoint; this only reads the screen,
//! builds the stdin of the next run and edits a query the way a click on a menu does.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use crate::plugin_tab::{
    FieldKind, MAX_CHOICES, MAX_FIELDS, MAX_RICH_ROWS, More, Pill, TabError, part, rgb_of,
};

/// A date filter that moves with the day (`tuong_doi` of the contract).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rel {
    Overdue,
    Today,
    Week,
}

impl Rel {
    pub const ALL: [Rel; 3] = [Rel::Overdue, Rel::Today, Rel::Week];

    pub fn key(self) -> &'static str {
        match self {
            Rel::Overdue => "qua_han",
            Rel::Today => "hom_nay",
            Rel::Week => "7_ngay",
        }
    }

    fn of(key: &str) -> Option<Rel> {
        Rel::ALL.into_iter().find(|r| r.key() == key)
    }
}

/// What one column is filtered by: any of some values (OR), or a relative date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Filter {
    Values(Vec<String>),
    Rel(Rel),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sort {
    pub col: String,
    pub desc: bool,
}

/// The triple a view saves: up to two group columns, one sort, the filters (AND across columns).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    pub group: Vec<String>,
    pub sort: Option<Sort>,
    pub filter: BTreeMap<String, Filter>,
}

/// The most levels of grouping (G14 item 6).
pub const MAX_LEVELS: usize = 2;

impl Query {
    pub fn is_empty(&self) -> bool {
        *self == Query::default()
    }

    /// `1` or `2` for a column that groups.
    pub fn level(&self, col: &str) -> Option<u8> {
        let i = self.group.iter().position(|c| c == col)?;
        Some(i as u8 + 1)
    }

    /// A column picked in the Group menu: a column in use leaves (the next moves up), a new one is
    /// the next level, and a third replaces level 2.
    pub fn pick_group(&self, col: &str) -> Query {
        let mut q = self.clone();
        if let Some(i) = q.group.iter().position(|c| c == col) {
            q.group.remove(i);
        } else if q.group.len() < MAX_LEVELS {
            q.group.push(col.to_owned());
        } else {
            q.group[MAX_LEVELS - 1] = col.to_owned();
        }
        q
    }

    pub fn no_group(&self) -> Query {
        Query {
            group: vec![],
            ..self.clone()
        }
    }

    /// A column picked in the Sort menu: A→Z, and Z→A when it was A→Z already.
    pub fn pick_sort(&self, col: &str) -> Query {
        let desc = matches!(&self.sort, Some(s) if s.col == col && !s.desc);
        Query {
            sort: Some(Sort {
                col: col.to_owned(),
                desc,
            }),
            ..self.clone()
        }
    }

    pub fn no_sort(&self) -> Query {
        Query {
            sort: None,
            ..self.clone()
        }
    }

    /// Ticks or unticks `value` of `col`; a relative date of the column goes away when a value is ticked.
    pub fn toggle_value(&self, col: &str, value: &str) -> Query {
        let mut q = self.clone();
        let mut values = match q.filter.remove(col) {
            Some(Filter::Values(v)) => v,
            _ => vec![],
        };
        match values.iter().position(|v| v == value) {
            Some(i) => {
                values.remove(i);
            }
            None => values.push(value.to_owned()),
        }
        if !values.is_empty() {
            q.filter.insert(col.to_owned(), Filter::Values(values));
        }
        q
    }

    /// Ticks a relative date of `col`, or unticks it when it is the one that is on.
    pub fn toggle_rel(&self, col: &str, rel: Rel) -> Query {
        let mut q = self.clone();
        if q.filter.get(col) == Some(&Filter::Rel(rel)) {
            q.filter.remove(col);
        } else {
            q.filter.insert(col.to_owned(), Filter::Rel(rel));
        }
        q
    }

    pub fn no_filter(&self) -> Query {
        Query {
            filter: BTreeMap::new(),
            ..self.clone()
        }
    }

    pub fn ticked(&self, col: &str, value: &str) -> bool {
        matches!(self.filter.get(col), Some(Filter::Values(v)) if v.iter().any(|x| x == value))
    }

    pub fn ticked_rel(&self, col: &str, rel: Rel) -> bool {
        self.filter.get(col) == Some(&Filter::Rel(rel))
    }

    /// How many columns are filtered.
    pub fn filters_on(&self) -> usize {
        self.filter.len()
    }

    /// `{nhom, sap_xep, loc}`: a view's triple and the overrides of a run.
    pub fn to_json(&self) -> Value {
        let loc: serde_json::Map<String, Value> = (self.filter.iter())
            .map(|(c, f)| {
                let v = match f {
                    Filter::Values(v) => json!(v),
                    Filter::Rel(r) => json!({ "tuong_doi": r.key() }),
                };
                (c.clone(), v)
            })
            .collect();
        json!({
            "nhom": self.group.iter().map(|c| json!({ "cot": c })).collect::<Vec<_>>(),
            "sap_xep": self.sort.as_ref().map(|s| json!({ "cot": s.col, "giam": s.desc })),
            "loc": loc,
        })
    }

    fn of(v: &Value, at: &str) -> Result<Query, String> {
        let bad = |m: &str| format!("{at}{m}");
        let mut q = Query::default();
        for g in v
            .get("nhom")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let col = g.get("cot").and_then(Value::as_str);
            q.group
                .push(col.ok_or_else(|| bad("a group has no `cot`"))?.to_owned());
        }
        match v.get("sap_xep") {
            None | Some(Value::Null) => {}
            Some(s) => {
                let col = s.get("cot").and_then(Value::as_str);
                q.sort = Some(Sort {
                    col: col.ok_or_else(|| bad("`sap_xep` has no `cot`"))?.to_owned(),
                    desc: s.get("giam").and_then(Value::as_bool).unwrap_or(false),
                });
            }
        }
        for (col, f) in v
            .get("loc")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let one = match f {
                Value::Array(a) => Filter::Values(
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                ),
                Value::Object(o) => o
                    .get("tuong_doi")
                    .and_then(Value::as_str)
                    .and_then(Rel::of)
                    .map(Filter::Rel)
                    .ok_or_else(|| bad("a relative filter is `qua_han`, `hom_nay` or `7_ngay`"))?,
                _ => return Err(bad("a filter is a list or `{tuong_doi}`")),
            };
            q.filter.insert(col.clone(), one);
        }
        Ok(q)
    }
}

/// One column of the list as SharePoint defines it (G14 principle 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColDef {
    pub name: String,
    pub label: String,
    pub kind: FieldKind,
    /// The column allows several values.
    pub multi: bool,
    /// The labels of a `choice` or `multichoice`, with their colours.
    pub choices: Vec<Pill>,
}

/// A view of the selector: `ALL` (`built_in`), then the saved ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewDef {
    pub name: String,
    pub built_in: bool,
    pub default: bool,
    pub query: Query,
    pub rules: Vec<crate::plugin_mau::Rule>,
}

/// The screen `bang_don`: the table itself is the `Table` of the screen and the rich parts are in its `More`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Orders {
    pub source: String,
    pub sources: Vec<String>,
    /// The view that ran, and what really ran (the view plus the overrides).
    pub view: String,
    pub applied: Query,
    pub views: Vec<ViewDef>,
    pub cols: Vec<ColDef>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// The groups each data row is in, level 1 first; empty for a group row and when not grouped.
    pub row_groups: Vec<Vec<String>>,
    pub has_more: bool,
    pub cursor: Option<String>,
    pub total: Option<u64>,
    pub notes: Vec<String>,
    /// What the plugin said about the search of this run (G14 v2 A5).
    pub tim: Option<crate::plugin_tim::TimInfo>,
    /// The distinct values of a column over the whole list (`gia_tri_cot`), asked when Filters opens.
    pub col_values: BTreeMap<String, Vec<String>>,
    /// `tim.ids`: the orders a search used, in rank; the next page sends them back instead of `tim`.
    pub search_ids: Option<Vec<String>>,
}

/// The answer of `truy_van.gia_tri_cot`: the distinct values of one column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColValues {
    pub col: String,
    pub values: Vec<String>,
}

/// The stdin that asks the plugin for the distinct values of a column of a source.
pub fn values_stdin(source: &str, col: &str) -> Value {
    json!({ "inputs": { "nguon": source }, "truy_van": { "gia_tri_cot": col } })
}

/// Reads `view: "gia_tri_cot"`; the blank value is left out (the panel has no row for it).
pub fn col_values(obj: &serde_json::Map<String, Value>) -> ColValues {
    let text = |k: &str| {
        let v = obj.get(k).and_then(Value::as_str);
        v.unwrap_or_default().to_owned()
    };
    let values = (obj
        .get("gia_tri")
        .and_then(Value::as_array)
        .into_iter()
        .flatten())
    .filter_map(|v| v.get("gia_tri").and_then(Value::as_str))
    .filter(|v| !v.trim().is_empty())
    .map(str::to_owned)
    .collect();
    ColValues {
        col: text("cot"),
        values,
    }
}

/// The answer of `tab che-do-xem-luu`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Views {
    pub source: String,
    pub views: Vec<ViewDef>,
    pub message: String,
}

impl Orders {
    pub fn col(&self, name: &str) -> Option<&ColDef> {
        self.cols.iter().find(|c| c.name == name)
    }

    /// The name shown for a column, or the name itself when the list has no such column.
    pub fn label<'a>(&'a self, name: &'a str) -> &'a str {
        self.col(name).map_or(name, |c| c.label.as_str())
    }

    /// Where the table has the cells of a column, if it shows it: the column titles of the table are
    /// the display names of `cot_hien`, in order, so the position of the display name is the index.
    pub fn shown_at(&self, name: &str) -> Option<usize> {
        let label = &self.col(name)?.label;
        self.columns.iter().position(|c| c == label)
    }

    /// Adds the next page below the rows kept (the plugin continues a group without a new group row).
    /// Past [`MAX_RICH_ROWS`] the first rows are dropped; the number dropped is returned (G14 v2 item 12.4).
    pub fn append(&mut self, more: &mut More, page: Orders, page_more: More) -> usize {
        // A page by position can repeat an order the rows before already have: it is left out.
        let key = |groups: &[String], id: &str| format!("{}\u{1f}{id}", groups.join("\u{1e}"));
        let mut have: BTreeSet<String> = (0..self.rows.len())
            .filter(|&i| !more.row_ids.get(i).is_none_or(String::is_empty))
            .map(|i| {
                let g = self.row_groups.get(i).map_or(&[][..], Vec::as_slice);
                key(g, &more.row_ids[i])
            })
            .collect();
        for (i, row) in page.rows.into_iter().enumerate() {
            let id = page_more.row_ids.get(i).cloned().unwrap_or_default();
            let groups = page.row_groups.get(i).cloned().unwrap_or_default();
            if !id.is_empty() && !have.insert(key(&groups, &id)) {
                continue;
            }
            self.rows.push(row);
            self.row_groups.push(groups);
            more.row_ids.push(id);
            more.cells
                .push(page_more.cells.get(i).cloned().unwrap_or_default());
            more.row_color
                .push(page_more.row_color.get(i).copied().flatten());
            more.group.push(page_more.group.get(i).cloned().flatten());
        }
        self.has_more = page.has_more;
        self.cursor = page.cursor;
        self.total = page.total.or(self.total);
        let drop = self.rows.len().saturating_sub(MAX_RICH_ROWS);
        if drop > 0 {
            self.rows.drain(..drop);
            self.row_groups.drain(..drop.min(self.row_groups.len()));
            more.row_ids.drain(..drop.min(more.row_ids.len()));
            more.cells.drain(..drop.min(more.cells.len()));
            more.row_color.drain(..drop.min(more.row_color.len()));
            more.group.drain(..drop.min(more.group.len()));
        }
        drop
    }
}

/// The answer of `tab sua-nhieu`: the orders written, and each one that was not with the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    pub done: Vec<String>,
    pub failed: Vec<(String, String)>,
    /// The command did not answer (time out, error): some orders may have been written.
    pub unsure: bool,
}

pub(crate) fn edited(obj: &serde_json::Map<String, Value>) -> Edited {
    let id = |v: &Value| match v {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    Edited {
        unsure: false,
        done: (obj
            .get("da_sua")
            .and_then(Value::as_array)
            .into_iter()
            .flatten())
        .map(id)
        .collect(),
        failed: (obj
            .get("loi")
            .and_then(Value::as_array)
            .into_iter()
            .flatten())
        .map(|e| {
            let why = e.get("ly_do").and_then(Value::as_str).unwrap_or_default();
            (e.get("id").map(id).unwrap_or_default(), why.to_owned())
        })
        .collect(),
    }
}

/// The stdin of `tab sua-nhieu`: the orders and only the columns the user touched (`null` clears).
pub fn many_stdin(source: &str, ids: &[String], values: &Value) -> Value {
    json!({ "inputs": { "nguon": source }, "ids": ids, "o": values })
}

/// The command that writes several orders, next to the tab's own: `tab sua-nhieu`.
pub fn many_command(command: &[String]) -> Option<Vec<String>> {
    crate::plugin_tim::side_command(command, "sua-nhieu")
}

/// The next page of the query that ran: the same stdin with the cursor the last page gave.
/// After a search, `ids` (the ranked orders of the first page) go in place of `tim`.
pub fn page_stdin(last: &Value, cursor: &str, ids: Option<&[String]>) -> Value {
    let mut v = last.clone();
    if let Some(q) = v.get_mut("truy_van").and_then(Value::as_object_mut) {
        q.remove("mo_tab");
        if let Some(ids) = ids {
            q.remove("tim");
            q.insert("ids".to_owned(), json!(ids));
        }
        q.insert("con_tro".to_owned(), json!(cursor));
    }
    v
}

fn kind_of(s: &str) -> Option<FieldKind> {
    Some(match s {
        "text" => FieldKind::Text,
        "multiline" => FieldKind::Multiline,
        "number" => FieldKind::Number,
        "date" => FieldKind::Date,
        "datetime" => FieldKind::DateTime,
        "choice" => FieldKind::Choice,
        "multichoice" => FieldKind::MultiChoice,
        "person" => FieldKind::Person,
        "link" => FieldKind::Link,
        "files" => FieldKind::Files,
        _ => return None,
    })
}

fn cols(v: Option<&Value>, at: &str) -> Result<Vec<ColDef>, TabError> {
    let shape = |m: String| TabError::Shape(format!("{at}{m}"));
    let Some(list) = v.and_then(Value::as_array) else {
        return Ok(vec![]);
    };
    if list.len() > MAX_FIELDS {
        return Err(shape(format!("more than {MAX_FIELDS} columns in `cot`")));
    }
    let mut out = Vec::new();
    for (i, c) in list.iter().enumerate() {
        let text = |k: &str| c.get(k).and_then(Value::as_str).map(str::to_owned);
        let name = text("ten").ok_or_else(|| shape(format!("cot[{i}] has no `ten`")))?;
        let kind = c.get("kieu").and_then(Value::as_str).and_then(kind_of);
        let kind = kind.ok_or_else(|| shape(format!("cot[{i}] has an unknown `kieu`")))?;
        let mut choices = Vec::new();
        for o in c
            .get("lua_chon")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let label = (o.get("gia_tri").and_then(Value::as_str))
                .ok_or_else(|| shape(format!("cot[{i}]: a choice has no `gia_tri`")))?;
            let color = rgb_of(o.get("mau")).unwrap_or(None);
            choices.push(Pill {
                label: label.to_owned(),
                color,
            });
        }
        choices.truncate(MAX_CHOICES);
        out.push(ColDef {
            label: text("ten_hien").unwrap_or_else(|| name.clone()),
            name,
            kind,
            multi: c.get("nhieu").and_then(Value::as_bool).unwrap_or(false),
            choices,
        });
    }
    Ok(out)
}

fn views_of(v: Option<&Value>, at: &str) -> Result<Vec<ViewDef>, TabError> {
    let mut out = Vec::new();
    for o in v.and_then(Value::as_array).into_iter().flatten() {
        let name = (o.get("ten").and_then(Value::as_str))
            .ok_or_else(|| TabError::Shape(format!("{at}a view has no `ten`")))?;
        let query = match o.get("ba") {
            Some(b) => Query::of(b, at).map_err(TabError::Shape)?,
            None => Query::default(),
        };
        out.push(ViewDef {
            name: name.to_owned(),
            built_in: o.get("co_san").and_then(Value::as_bool).unwrap_or(false),
            default: o.get("mac_dinh").and_then(Value::as_bool).unwrap_or(false),
            query,
            rules: crate::plugin_mau::rules_from_json(o.get("mau")),
        });
    }
    Ok(out)
}

fn strings(v: Option<&Value>) -> Vec<String> {
    (v.and_then(Value::as_array).into_iter().flatten())
        .filter_map(|s| s.as_str().map(str::to_owned))
        .collect()
}

/// Reads `bang_don`: its rows are read as a rich `table`, so a row, a group and a colour are checked
/// as in G14; the groups of each row are kept beside.
pub(crate) fn orders(
    obj: &serde_json::Map<String, Value>,
    plugin_dir: &Path,
    at: &str,
) -> Result<(Orders, More, bool), TabError> {
    let shape = |m: &str| TabError::Shape(format!("{at}{m}"));
    let as_table = json!({
        "view": "table",
        "rich": true,
        "columns": obj.get("columns").cloned().unwrap_or(json!([])),
        "rows": obj.get("dong").cloned().unwrap_or(json!([])),
    });
    let p = part(&as_table, plugin_dir, at, false)?;
    let crate::plugin_tab::TabBody::Table { columns, rows } = p.body else {
        return Err(shape("the rows are not a table"));
    };
    let row_groups = (obj
        .get("dong")
        .and_then(Value::as_array)
        .into_iter()
        .flatten())
    .take(rows.len())
    .map(|r| strings(r.get("nhom")))
    .collect();
    let source = (obj.get("nguon").and_then(Value::as_str)).unwrap_or_default();
    // `nguon_ds` is `[{ten, ten_hien}]`; a plain list of names is read too.
    let mut sources: Vec<String> = (obj
        .get("nguon_ds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten())
    .filter_map(|s| s.as_str().or_else(|| s.get("ten").and_then(Value::as_str)))
    .map(str::to_owned)
    .collect();
    if !source.is_empty() && !sources.iter().any(|s| s == source) {
        sources.push(source.to_owned());
    }
    let applied = match obj.get("ap_dung") {
        Some(a) => Query::of(a, at).map_err(TabError::Shape)?,
        None => Query::default(),
    };
    let orders = Orders {
        source: source.to_owned(),
        sources,
        view: (obj.get("che_do_xem").and_then(Value::as_str))
            .unwrap_or("ALL")
            .to_owned(),
        applied,
        views: views_of(obj.get("ds_che_do_xem"), at)?,
        cols: cols(obj.get("cot"), at)?,
        columns,
        rows,
        row_groups,
        has_more: obj
            .get("has_more")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        cursor: obj
            .get("con_tro")
            .and_then(Value::as_str)
            .map(str::to_owned),
        total: obj.get("tong").and_then(Value::as_u64),
        notes: strings(obj.get("ghi_chu")),
        tim: obj
            .get("tim")
            .and_then(crate::plugin_tim::TimInfo::from_json),
        col_values: BTreeMap::new(),
        search_ids: (obj.get("tim").and_then(|t| t.get("ids")))
            .and_then(Value::as_array)
            .map(|a| {
                (a.iter())
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                    .collect()
            }),
    };
    Ok((orders, p.more, p.truncated))
}

pub(crate) fn views(obj: &serde_json::Map<String, Value>, at: &str) -> Result<Views, TabError> {
    Ok(Views {
        source: obj
            .get("nguon")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        views: views_of(obj.get("ds_che_do_xem"), at)?,
        message: (obj.get("thong_bao").and_then(Value::as_str))
            .unwrap_or_default()
            .to_owned(),
    })
}

/// What the first run of the Orders tab sends: a `truy_van` makes the plugin answer `bang_don`.
pub fn first_stdin() -> Value {
    json!({ "truy_van": {} })
}

/// A run of the tab: source and view; with `over` the group, sort and filters replace the view's.
pub fn run_stdin(source: &str, view: &str, over: Option<&Query>) -> Value {
    let mut q = json!({ "che_do_xem": view });
    if let Some(over) = over {
        for (k, v) in over.to_json().as_object().into_iter().flatten() {
            q[k] = v.clone();
        }
    }
    json!({ "inputs": { "nguon": source }, "truy_van": q })
}

/// The list (source, view) a run asks for when a kept copy can stand in for its answer: `None`
/// inside is the one the tab opens with. A run that says its own group, sort, filters or search
/// has no copy.
pub fn kept_as(stdin: &Value) -> Option<Option<(String, String)>> {
    let q = stdin["truy_van"].as_object()?;
    if q.len() == 1 && q.get("mo_tab") == Some(&json!(true)) {
        return Some(None);
    }
    let view = q.get("che_do_xem")?.as_str()?;
    let source = stdin["inputs"]["nguon"].as_str()?;
    (q.len() == 1).then(|| Some((source.to_owned(), view.to_owned())))
}

/// What view management commands send to `tab che-do-xem-luu`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewOp {
    Save {
        name: String,
        query: Query,
        rules: Vec<crate::plugin_mau::Rule>,
    },
    Overwrite {
        name: String,
        query: Query,
    },
    Rename {
        name: String,
        new: String,
    },
    Delete {
        name: String,
    },
    SetDefault {
        name: String,
    },
    ClearDefault,
    SetRules {
        name: String,
        rules: Vec<crate::plugin_mau::Rule>,
    },
}

impl ViewOp {
    pub fn stdin(&self, source: &str) -> Value {
        let mut v = json!({ "inputs": { "nguon": source } });
        match self {
            ViewOp::Save { name, query, rules } => {
                v["thao_tac"] = json!("luu");
                v["ten"] = json!(name);
                v["truy_van"] = query.to_json();
                if !rules.is_empty() {
                    v["mau"] = crate::plugin_mau::rules_to_json(rules);
                }
            }
            ViewOp::Overwrite { name, query } => {
                v["thao_tac"] = json!("ghi_de");
                v["ten"] = json!(name);
                v["truy_van"] = query.to_json();
            }
            ViewOp::Rename { name, new } => {
                v["thao_tac"] = json!("doi_ten");
                v["ten"] = json!(name);
                v["ten_moi"] = json!(new);
            }
            ViewOp::Delete { name } => {
                v["thao_tac"] = json!("xoa");
                v["ten"] = json!(name);
            }
            ViewOp::SetDefault { name } => {
                v["thao_tac"] = json!("mac_dinh");
                v["ten"] = json!(name);
            }
            ViewOp::ClearDefault => {
                v["thao_tac"] = json!("bo_mac_dinh");
            }
            ViewOp::SetRules { name, rules } => {
                v["thao_tac"] = json!("mau_ghi");
                v["ten"] = json!(name);
                v["mau"] = crate::plugin_mau::rules_to_json(rules);
            }
        }
        v
    }
}

/// The command of the Orders tab: the plugin's `tab don`.
pub fn is_orders_command(command: &[String]) -> bool {
    matches!(command, [.., tab, don] if tab == "tab" && don == "don")
}

/// The command that saves views, next to the tab's own: `tab che-do-xem-luu`.
pub fn views_command(command: &[String]) -> Option<Vec<String>> {
    is_orders_command(command).then(|| {
        let mut c = command.to_vec();
        *c.last_mut().expect("checked above") = "che-do-xem-luu".to_owned();
        c
    })
}

/// A key for each row of the table: a data row by (its groups, `ID`), since one `ID` can be in two
/// groups; a group row by its path. A key that came twice gets a number, so no two rows share one.
pub fn row_keys(more: &More, row_groups: &[Vec<String>]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut top = String::new();
    (0..more.row_ids.len())
        .map(|i| {
            let key = match more.group.get(i).and_then(Option::as_ref) {
                Some(g) => {
                    if g.level == 1 {
                        top = g.label.clone();
                    }
                    format!(
                        "g{}\u{1f}{}\u{1f}{}",
                        g.level,
                        if g.level > 1 { &top } else { "" },
                        g.label
                    )
                }
                None => {
                    let path = row_groups
                        .get(i)
                        .map(|g| g.join("\u{1f}"))
                        .unwrap_or_default();
                    format!("d\u{1f}{path}\u{1f}{}", more.row_ids[i])
                }
            };
            let mut unique = key.clone();
            let mut n = 1;
            while !seen.insert(unique.clone()) {
                n += 1;
                unique = format!("{key}\u{1f}{n}");
            }
            unique
        })
        .collect()
}

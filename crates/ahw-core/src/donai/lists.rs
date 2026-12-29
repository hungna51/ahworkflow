//! The orders of a source as Lists has them now (G23): filtered, counted and grouped here, so
//! the model never counts. Days are the days of Việt Nam.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use chrono::{DateTime, FixedOffset, NaiveDate, Utc};
use serde_json::{Map, Value, json};

use super::settings::Settings;
use super::status::{OrderRow, Waiting};
use super::teams::{self, IN_CHARGE, PluginRun};

/// How the title of the column of the delivery day begins.
const DELIVERY: &str = "納期";
/// Orders shown when the caller sets no limit.
const SHOWN: usize = 60;

const STOPPED: &str = "dừng (STOP)";
const NOT_DUE: &str = "chưa có hạn";
const DONE: &str = "đã xong";
/// The groups an answer goes through, in this order (spec 19).
const GROUPS: [&str; 7] = [
    "chưa ai nhận",
    "đã nhận, chưa làm",
    "đang làm",
    "đang check",
    NOT_DUE,
    STOPPED,
    DONE,
];

fn viet_nam() -> FixedOffset {
    FixedOffset::east_opt(7 * 3600).expect("a real offset")
}

pub(super) fn now() -> DateTime<FixedOffset> {
    Utc::now().with_timezone(&viet_nam())
}

pub(super) fn say_day(day: NaiveDate) -> String {
    day.format("%d/%m/%Y").to_string()
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// Whether a cell with several values ("A, B") has `value`.
fn has(cell: &str, value: &str) -> bool {
    cell.split(',').any(|part| same(part, value))
}

/// One order of a source.
#[derive(Debug, Clone)]
pub(super) struct Row {
    pub id: String,
    pub code: String,
    pub status: String,
    pub due: Option<NaiveDate>,
    pub delivery: String,
    pub assignee: String,
    pub checker: String,
    pub in_charge: String,
    pub level: String,
    pub done: bool,
}

impl Row {
    fn new(v: &Value) -> Option<Self> {
        let text = |v: &Value| match v {
            Value::String(s) => s.trim().to_owned(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let column = |start: &str| {
            (v["cot"].as_object().into_iter().flatten())
                .find(|(title, _)| title.trim_start().starts_with(start))
                .map_or_else(String::new, |(_, v)| text(v))
        };
        Some(Self {
            id: text(&v["id"]),
            code: text(&v["ma"]),
            status: text(&v["trang_thai"]),
            due: (v["han"].as_str())
                .and_then(|h| DateTime::parse_from_rfc3339(h).ok())
                .map(|h| h.with_timezone(&viet_nam()).date_naive()),
            delivery: column(DELIVERY),
            assignee: text(&v["nguoi_lam"]),
            checker: text(&v["nguoi_check"]),
            in_charge: column(IN_CHARGE),
            level: text(&v["do_kho"]).trim_end_matches(".0").to_owned(),
            done: v["xong"].as_bool()?,
        })
    }

    fn group(&self) -> &'static str {
        if self.done {
            DONE
        } else if has(&self.status, "STOP") {
            STOPPED
        } else if self.due.is_none() {
            NOT_DUE
        } else if has(&self.status, "Đang check") {
            "đang check"
        } else if has(&self.status, "Đang triển khai") {
            "đang làm"
        } else if self.assignee.is_empty() {
            "chưa ai nhận"
        } else {
            "đã nhận, chưa làm"
        }
    }

    fn day(&self) -> String {
        self.due.map(say_day).unwrap_or_default()
    }

    /// Whether a person means this order by `name`: its code. Lists marks some codes with `*`.
    pub fn is_code(&self, name: &str) -> bool {
        let bare = |s: &str| s.trim().trim_end_matches('*').to_lowercase();
        !bare(name).is_empty() && bare(&self.code) == bare(name)
    }

    /// How the order stands, in short.
    pub fn brief(&self) -> Value {
        json!({"trang_thai": self.status, "han": self.day(), "nguoi_lam": self.assignee,
            "xong": self.done})
    }
}

/// A source as it was read.
pub(super) struct Source {
    pub name: String,
    pub rows: Vec<Row>,
    /// The names of all the sources the plugin has.
    pub names: Vec<String>,
}

pub(super) fn read(run: &dyn PluginRun, source: &str) -> Result<Source, String> {
    let answer = teams::list_orders(run, source, &[DELIVERY, IN_CHARGE])
        .map_err(|e| format!("không đọc được đơn trên Lists: {e}"))?;
    let rows = (answer["don"].as_array())
        .and_then(|all| all.iter().map(Row::new).collect())
        .ok_or("plugin Teams bản cũ không cho biết đơn nào đã xong: cập nhật plugin Teams")?;
    let names = (answer["cac_nguon"].as_array().into_iter().flatten())
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect();
    Ok(Source {
        name: source.to_owned(),
        rows,
        names,
    })
}

/// The names of all the order lists the plugin has.
pub(crate) fn source_names(run: &dyn PluginRun) -> Result<Vec<String>, String> {
    read(run, "").map(|s| s.names)
}

/// Why an order counts as given out twice (spec 20).
pub(super) struct Twice<'a> {
    /// The name of the AI account on Lists.
    pub ai: String,
    pub settings: &'a Settings,
    /// The sessions of AHW by the id of their order, of this source only.
    pub sessions: BTreeMap<&'a str, &'a OrderRow>,
}

impl Twice<'_> {
    /// The sign that this machine works on an order Lists gave to somebody else.
    pub fn sign(&self, row: &Row) -> Option<&'static str> {
        if row.done || row.assignee.is_empty() || has(&row.assignee, &self.ai) {
            return None;
        }
        let session = self.sessions.get(row.id.as_str());
        if session.is_some_and(|s| s.waiting != Waiting::Submitted) {
            return Some("có phiên AI chưa nộp");
        }
        // Later on the drawing may be one somebody sent to be checked.
        let early = ["Chưa triển khai", "Đang triển khai"];
        (early.iter().any(|s| has(&row.status, s)) && self.drawn(&row.code))
            .then_some("máy này đã có bản vẽ")
    }

    /// Whether a folder the AI may write to has the drawing of the order.
    fn drawn(&self, code: &str) -> bool {
        let code = code.trim().trim_end_matches('*');
        let mut parts = Path::new(code).components();
        // The code comes from Lists; it may name a folder, not lead out of it.
        let plain = matches!(parts.next(), Some(Component::Normal(n)) if n == code)
            && parts.next().is_none();
        plain
            && (self.settings.folders.iter())
                .filter(|f| f.write)
                .any(|f| f.path.join(code).join(format!("{code}-s.dxf")).is_file())
    }
}

/// What the caller asked for.
struct Filter {
    /// Due before today, neither done nor stopped.
    late: bool,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    status: String,
    assignee: String,
    free: bool,
    shown: usize,
}

impl Filter {
    fn new(args: &Value, today: NaiveDate) -> Result<Self, String> {
        let text = |name: &str| args[name].as_str().unwrap_or_default().trim().to_owned();
        let day = |name: &str| match text(name).as_str() {
            "" => Ok(None),
            s => (s.parse::<NaiveDate>().map(Some))
                .map_err(|_| format!("`{name}` phải viết dạng năm-tháng-ngày, ví dụ 2026-12-26")),
        };
        let (mut from, mut to) = (day("tu_ngay")?, day("den_ngay")?);
        let due = text("han");
        if !due.is_empty() && (from.is_some() || to.is_some()) {
            return Err("dùng `han` hoặc `tu_ngay`, `den_ngay`, không dùng cả hai".into());
        }
        match due.as_str() {
            "" | "qua_han" => {}
            "hom_nay" => (from, to) = (Some(today), Some(today)),
            _ => return Err("`han` chỉ nhận `hom_nay` hoặc `qua_han`".into()),
        }
        Ok(Self {
            late: due == "qua_han",
            from,
            to,
            status: text("trang_thai"),
            assignee: text("nguoi_lam").to_lowercase(),
            free: args["chua_ai_nhan"] == true,
            shown: (args["toi_da"].as_u64()).map_or(SHOWN, |n| n.clamp(1, 500) as usize),
        })
    }

    /// Everything but `late`.
    fn takes(&self, row: &Row) -> bool {
        let day = |ok: &dyn Fn(NaiveDate) -> bool| row.due.is_some_and(ok);
        // Rows of old years have neither a status nor a day.
        (!row.status.is_empty() || row.due.is_some())
            && (!row.done || !self.status.is_empty())
            && (self.status.is_empty() || has(&row.status, &self.status))
            && self.from.is_none_or(|from| day(&|d| d >= from))
            && self.to.is_none_or(|to| day(&|d| d <= to))
            && row.assignee.to_lowercase().contains(&self.assignee)
            && (!self.free || row.assignee.is_empty() && row.group() != STOPPED)
    }
}

fn order(a: &Row, b: &Row) -> Ordering {
    let rank = |r: &Row| GROUPS.iter().position(|g| *g == r.group());
    (rank(a), a.due, &a.code).cmp(&(rank(b), b.due, &b.code))
}

/// The answer of `liet_ke_don`. `twice` may be an error: the list is still good without it.
pub(super) fn answer(
    source: &Source,
    args: &Value,
    twice: &Result<Twice, String>,
) -> Result<Value, String> {
    let now = now();
    let today = now.date_naive();
    let filter = Filter::new(args, today)?;
    if !filter.status.is_empty() && !source.rows.iter().any(|r| has(&r.status, &filter.status)) {
        let known: BTreeSet<&str> = (source.rows.iter())
            .flat_map(|r| r.status.split(',').map(str::trim))
            .filter(|s| !s.is_empty())
            .collect();
        let known: Vec<&str> = known.into_iter().collect();
        return Err(format!(
            "không đơn nào có trạng thái `{}`. Các trạng thái đang có: {}",
            filter.status,
            known.join("; ")
        ));
    }
    // Looked up once: each may read the disk.
    let signs: BTreeMap<&str, &str> = (twice.iter())
        .flat_map(|t| (source.rows.iter()).filter_map(|r| Some((r.id.as_str(), t.sign(r)?))))
        .collect();
    let sign = |row: &Row| signs.get(row.id.as_str()).copied();
    let mut told: Vec<(&Row, &str)> = (source.rows.iter())
        .filter_map(|r| Some((r, sign(r)?)))
        .collect();
    told.sort_by(|(a, _), (b, _)| order(a, b));

    let is_late = |r: &&Row| !r.done && r.due.is_some_and(|d| d < today);
    let mut stopped = Vec::new();
    let mut rows: Vec<&Row> = source.rows.iter().filter(|r| filter.takes(r)).collect();
    if filter.late {
        rows.retain(is_late);
        let apart: Vec<&Row>;
        (apart, rows) = rows.into_iter().partition(|r| r.group() == STOPPED);
        stopped = apart.iter().map(|r| r.code.as_str()).collect();
    }
    rows.sort_by(|a, b| {
        let first = |r: &Row| sign(r).is_none();
        (first(a).cmp(&first(b))).then_with(|| order(a, b))
    });

    let mut groups = Map::new();
    for name in GROUPS {
        let n = rows.iter().filter(|r| r.group() == name).count();
        if n > 0 {
            groups.insert(name.into(), json!(n));
        }
    }
    let line = |r: &&Row| {
        let mut v = json!({"nhom": r.group(), "ma": r.code, "id": r.id, "han": r.day(),
            "ngay_giao": r.delivery, "trang_thai": r.status, "nguoi_lam": r.assignee,
            "nguoi_check": r.checker, "phu_trach": r.in_charge, "do_kho": r.level});
        if let Some(why) = sign(r) {
            v["giao_trung"] = json!(why);
        }
        let session = twice.as_ref().ok().and_then(|t| t.sessions.get(&*r.id));
        if let Some(s) = session {
            v["phien_ai"] = json!(s.waiting.words());
        }
        v
    };
    let mut out = json!({
        "nguon": source.name,
        "doc_luc": now.format("%H:%M %d/%m/%Y").to_string(),
        "hom_nay": say_day(today),
        "tong": rows.len(),
        "chua_hien": rows.len().saturating_sub(filter.shown),
        "theo_nhom": groups,
        "giao_trung": (told.iter())
            .map(|(r, why)| json!({"ma": r.code, "id": r.id, "nguoi_lam": r.assignee,
                "han": r.day(), "dau_hieu": why}))
            .collect::<Vec<_>>(),
        "don": rows.iter().take(filter.shown).map(line).collect::<Vec<_>>(),
    });
    if filter.late {
        out["stop_qua_han"] = json!(stopped);
    }
    if let Err(why) = twice {
        out["giao_trung_loi"] = json!(format!("chưa kiểm được đơn giao trùng: {why}"));
    }
    Ok(out)
}

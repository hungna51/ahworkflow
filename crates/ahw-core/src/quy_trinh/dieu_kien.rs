//! When the processes of this machine open a session (`quy-trinh.json`), and what already
//! matched (`da-khop.json`). Kept here, not in the skill: a skill is copied to other machines,
//! and each of them would open sessions by itself.
//!
//! This only says what should happen; the app opens sessions and rings the bell.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Days, Local, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::plain_name;
use crate::donai::order::OrderRef;
use crate::store::write_atomic;

const VERSION: u32 = 1;
/// A time this long past was slept through or the app was closed: only told, never run.
const LATE_MIN: i64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    /// An allowed person gave an order to the AI.
    NewOrder,
    StatusChange,
    /// An allowed person wrote a command in Teams.
    Command,
    Clock,
}

impl When {
    /// What Teams tells of; the inbox hears it, not the look at the list.
    pub fn from_teams(self) -> bool {
        matches!(self, Self::NewOrder | Self::Command)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Col {
    Level,
    Company,
    /// The days left until the deadline.
    Deadline,
    Status,
    Plates,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Is,
    IsNot,
    From,
    UpTo,
}

impl Col {
    pub const ALL: [Self; 5] = [
        Self::Level,
        Self::Company,
        Self::Deadline,
        Self::Status,
        Self::Plates,
    ];

    pub fn ops(self) -> &'static [Op] {
        match self {
            Self::Level => &[Op::UpTo, Op::From, Op::Is],
            Self::Company | Self::Status => &[Op::Is, Op::IsNot],
            Self::Deadline => &[Op::UpTo],
            Self::Plates => &[Op::UpTo, Op::From],
        }
    }

    fn is_number(self) -> bool {
        matches!(self, Self::Level | Self::Deadline | Self::Plates)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter {
    pub col: Col,
    pub op: Op,
    pub value: String,
}

/// What is known of an order; `None` or empty when its row does not say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Order {
    pub code: String,
    pub company: String,
    pub level: Option<i64>,
    pub deadline: Option<NaiveDate>,
    pub status: Vec<String>,
    pub plates: Option<i64>,
}

impl Order {
    /// From the row `doc-don` of the Teams plugin gives.
    pub fn from_row(row: &Value) -> Self {
        let text = |v: &Value| match v {
            Value::String(s) => s.trim().to_owned(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        // Lists writes a whole number as "3.0" too.
        let number = |s: String| s.parse::<f64>().ok().map(|n| n.round() as i64);
        // The columns carry the titles the office gave them, in any case.
        let cell = |title: &str| {
            (row["cot"].as_object().into_iter().flatten())
                .filter(|(k, _)| k.trim().to_lowercase() == title)
                .map(|(_, v)| text(v))
                .find(|v| !v.is_empty())
                .unwrap_or_default()
        };
        Self {
            code: text(&row["ma"]),
            company: cell("công ty"),
            level: number(text(&row["do_kho"])),
            deadline: DateTime::parse_from_rfc3339(&text(&row["han"]))
                .ok()
                .map(|d| d.with_timezone(&Local).date_naive()),
            status: (text(&row["trang_thai"]).split(','))
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect(),
            plates: number(cell("số lượng bản vẽ")),
        }
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

impl Filter {
    /// Why it can never match anything.
    pub fn problem(&self) -> Option<&'static str> {
        if !self.col.ops().contains(&self.op) {
            return Some("Phép so không dùng được cho cột này.");
        }
        if self.value.trim().is_empty() {
            return Some("Chưa nhập giá trị.");
        }
        if self.col.is_number() && self.value.trim().parse::<i64>().is_err() {
            return Some("Giá trị phải là số.");
        }
        None
    }

    /// What the order does not say matches no filter, not even "is not".
    pub fn matches(&self, order: &Order, today: NaiveDate) -> bool {
        if self.problem().is_some() {
            return false;
        }
        let number = |have: Option<i64>| {
            let (Some(have), Ok(want)) = (have, self.value.trim().parse::<i64>()) else {
                return false;
            };
            match self.op {
                Op::Is => have == want,
                Op::IsNot => have != want,
                Op::From => have >= want,
                Op::UpTo => have <= want,
            }
        };
        match self.col {
            Col::Level => number(order.level),
            Col::Plates => number(order.plates),
            Col::Deadline => number(order.deadline.map(|d| (d - today).num_days())),
            Col::Company => {
                !order.company.trim().is_empty()
                    && same(&order.company, &self.value) == (self.op == Op::Is)
            }
            Col::Status => {
                !order.status.is_empty()
                    && order.status.iter().any(|s| same(s, &self.value)) == (self.op == Op::Is)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    pub id: String,
    pub when: When,
    /// Of a clock rule: "17:00", local.
    #[serde(default)]
    pub time: String,
    /// Of a clock rule: Monday first.
    #[serde(default)]
    pub days: [bool; 7],
    /// All of them must match.
    #[serde(default)]
    pub filters: Vec<Filter>,
    /// Opens the session; off, it only rings the bell.
    #[serde(default)]
    pub auto: bool,
    /// When it was written, or last changed in what it matches.
    #[serde(default)]
    pub since_ms: u64,
}

impl Rule {
    pub fn matches(&self, order: &Order, today: NaiveDate) -> bool {
        self.filters.iter().all(|f| f.matches(order, today))
    }

    fn take(&self, orders: &BTreeMap<String, Order>, today: NaiveDate) -> Vec<(String, String)> {
        (orders.iter())
            .filter(|(_, o)| self.matches(o, today))
            .map(|(key, o)| (key.clone(), o.code.clone()))
            .collect()
    }

    fn clock(&self) -> Option<NaiveTime> {
        (self.when == When::Clock)
            .then(|| NaiveTime::parse_from_str(self.time.trim(), "%H:%M").ok())
            .flatten()
    }

    fn on_day(&self, day: NaiveDate) -> bool {
        self.days[day.weekday().num_days_from_monday() as usize]
    }

    pub fn problem(&self) -> Option<&'static str> {
        if self.when == When::Clock {
            if self.clock().is_none() {
                return Some("Giờ phải viết dạng 17:00.");
            }
            if !self.days.contains(&true) {
                return Some("Chưa chọn ngày nào trong tuần.");
            }
        }
        self.filters.iter().find_map(Filter::problem)
    }

    /// The next time a clock rule is due after `now`.
    pub fn next(&self, now: NaiveDateTime) -> Option<NaiveDateTime> {
        let at = self.clock()?;
        (0..=7)
            .filter_map(|d| now.date().checked_add_days(Days::new(d)))
            .filter(|d| self.on_day(*d))
            .map(|d| d.and_time(at))
            .find(|t| *t > now)
    }

    /// What it matches, apart from the switch.
    fn same_match(&self, other: &Self) -> bool {
        (self.when, &self.time, self.days, &self.filters)
            == (other.when, &other.time, other.days, &other.filters)
    }
}

/// A skill shown and run as a process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Process {
    pub name: String,
    pub skill: String,
    /// One session for each order; else one session for the whole job.
    pub per_order: bool,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    pub version: u32,
    pub processes: Vec<Process>,
}

const EVERY_DAY: [bool; 7] = [true; 7];

impl Default for Book {
    /// The three processes of a new install. Nothing opens by itself.
    fn default() -> Self {
        let rule = |id: &str, when, time: &str, filters| Rule {
            id: id.into(),
            when,
            time: time.into(),
            days: if time.is_empty() {
                [false; 7]
            } else {
                EVERY_DAY
            },
            filters,
            auto: false,
            since_ms: 0,
        };
        let process = |name: &str, skill: &str, per_order, rules| Process {
            name: name.into(),
            skill: skill.into(),
            per_order,
            rules,
        };
        let easy = Filter {
            col: Col::Level,
            op: Op::UpTo,
            value: "3".into(),
        };
        Self {
            version: VERSION,
            processes: vec![
                process(
                    "Làm đơn",
                    "ohta-lamdon",
                    true,
                    vec![rule("lam-don-1", When::NewOrder, "", vec![easy])],
                ),
                process(
                    "Check hằng ngày",
                    "ohta-check",
                    false,
                    vec![rule("check-1", When::Clock, "17:00", Vec::new())],
                ),
                process("Báo giá", "ohta-baogia", true, Vec::new()),
            ],
        }
    }
}

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("quy-trinh")
}

fn read_json<T: Default + for<'a> Deserialize<'a>>(path: &Path) -> Result<T, String> {
    match std::fs::read(path) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{} bị hỏng: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn write_json(path: &Path, value: &impl Serialize) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    write_atomic(path, &bytes).map_err(|e| format!("{}: {e}", path.display()))
}

impl Book {
    /// A file that cannot be read is an error, so nothing opens and nothing is written over it.
    pub fn load(data_dir: &Path) -> Result<Self, String> {
        let book: Self = read_json(&dir(data_dir).join("quy-trinh.json"))?;
        if book.version > VERSION {
            return Err("Danh sách quy trình do bản AHW mới hơn ghi. Cập nhật AHW.".into());
        }
        Ok(book)
    }

    pub fn check(&self) -> Result<(), String> {
        let mut names = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for p in &self.processes {
            if p.name.trim().is_empty() || !names.insert(p.name.trim().to_lowercase()) {
                return Err(format!("Tên quy trình \"{}\" trống hoặc đã có.", p.name));
            }
            if !plain_name(&p.skill) {
                return Err(format!("Quy trình \"{}\" chưa chọn skill.", p.name));
            }
            for r in &p.rules {
                if !ids.insert(r.id.as_str()) {
                    return Err(format!("Quy trình \"{}\" có điều kiện trùng mã.", p.name));
                }
                if let Some(why) = r.problem() {
                    return Err(format!("{}: {why}", p.name));
                }
            }
        }
        Ok(())
    }

    /// Saves over `old`. A rule that now matches other things starts anew at `now_ms`.
    pub fn save(&mut self, data_dir: &Path, old: &Self, now_ms: u64) -> Result<(), String> {
        self.check()?;
        let before: BTreeMap<&str, &Rule> = (old.processes.iter())
            .flat_map(|p| &p.rules)
            .map(|r| (r.id.as_str(), r))
            .collect();
        for r in self.processes.iter_mut().flat_map(|p| &mut p.rules) {
            if before.get(r.id.as_str()).is_none_or(|b| !b.same_match(r)) {
                r.since_ms = now_ms;
            }
        }
        // Read first: a broken file is not written over.
        Self::load(data_dir)?;
        write_json(&dir(data_dir).join("quy-trinh.json"), self)
    }

    pub fn process_of(&self, rule: &str) -> Option<&Process> {
        (self.processes.iter()).find(|p| p.rules.iter().any(|r| r.id == rule))
    }

    fn rules(&self) -> impl Iterator<Item = (&Process, &Rule)> {
        (self.processes.iter()).flat_map(|p| p.rules.iter().map(move |r| (p, r)))
    }

    /// Whether a rule needs what Teams tells.
    pub fn hears_teams(&self) -> bool {
        self.rules().any(|(_, r)| r.when.from_teams())
    }

    pub fn hears(&self, when: When) -> bool {
        self.rules().any(|(_, r)| r.when == when)
    }

    /// Whether a rule needs the list of orders.
    pub fn wants_orders(&self) -> bool {
        self.rules().any(|(p, r)| match r.when {
            When::StatusChange => true,
            When::Clock => p.per_order || !r.filters.is_empty(),
            When::NewOrder | When::Command => false,
        })
    }

    /// The orders a missed time would have taken; `None` when its rule is gone or takes none.
    pub fn missed(
        &self,
        fire: &Fire,
        orders: &BTreeMap<String, Order>,
        today: NaiveDate,
    ) -> Option<Vec<(String, String)>> {
        let (_, rule) = self.rules().find(|(p, r)| {
            fire.id.starts_with(&format!("{}:{}:", r.id, r.since_ms))
                && (p.per_order || !r.filters.is_empty())
        })?;
        Some(rule.take(orders, today))
    }
}

/// What one rule already did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Done {
    /// The version of the rule this belongs to.
    since_ms: u64,
    /// The orders were looked at once; what matched then is not new.
    looked: bool,
    orders: BTreeSet<String>,
    /// The last day a clock rule was handled.
    day: Option<NaiveDate>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ledger {
    rules: BTreeMap<String, Done>,
}

/// Something matched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fire {
    /// The same match has the same id, so it is told and run once.
    pub id: String,
    pub process: String,
    pub skill: String,
    /// The session may open by itself.
    pub auto: bool,
    /// The orders, by key and code; empty for a job of no order.
    pub orders: Vec<(String, String)>,
    pub per_order: bool,
    pub why: Why,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    Match,
    /// Two processes want the same order: the user chooses.
    Both,
    /// The app was closed at this time.
    Missed(String),
}

impl Ledger {
    pub fn load(data_dir: &Path) -> Result<Self, String> {
        read_json(&dir(data_dir).join("da-khop.json"))
    }

    pub fn save(&self, data_dir: &Path) -> Result<(), String> {
        write_json(&dir(data_dir).join("da-khop.json"), self)
    }

    fn of(&mut self, rule: &Rule) -> &mut Done {
        let done = self.rules.entry(rule.id.clone()).or_default();
        if done.since_ms != rule.since_ms {
            *done = Done {
                since_ms: rule.since_ms,
                ..Done::default()
            };
        }
        done
    }

    /// Whether the clock of a rule is due.
    pub fn clock_due(&self, rule: &Rule, now: NaiveDateTime, since: NaiveDateTime) -> bool {
        let Some(at) = rule.clock() else { return false };
        let at = now.date().and_time(at);
        let handled = self.rules.get(&rule.id).is_some_and(|d| {
            d.since_ms == rule.since_ms && d.day.is_some_and(|day| day >= now.date())
        });
        rule.on_day(now.date()) && at <= now && since <= at && !handled
    }

    /// One look. `orders` are the orders in work, by key; `None` when they could not be read,
    /// and then nothing is taken for new or for gone. `local` gives the local time of a rule's
    /// `since_ms`.
    pub fn look(
        &mut self,
        book: &Book,
        orders: Option<&BTreeMap<String, Order>>,
        now: NaiveDateTime,
        local: impl Fn(u64) -> NaiveDateTime,
    ) -> Vec<Fire> {
        let mut fires = Vec::new();
        for p in &book.processes {
            for r in p.rules.iter().filter(|r| r.problem().is_none()) {
                match r.when {
                    When::Clock => fires.extend(self.clock(p, r, orders, now, &local)),
                    When::StatusChange => fires.extend(self.status(p, r, orders, now.date())),
                    When::NewOrder | When::Command => {}
                }
            }
        }
        choose(&mut fires);
        let known: BTreeSet<&str> = (book.processes.iter())
            .flat_map(|p| &p.rules)
            .map(|r| r.id.as_str())
            .collect();
        self.rules.retain(|id, _| known.contains(id.as_str()));
        fires
    }

    fn clock(
        &mut self,
        p: &Process,
        r: &Rule,
        orders: Option<&BTreeMap<String, Order>>,
        now: NaiveDateTime,
        local: &impl Fn(u64) -> NaiveDateTime,
    ) -> Option<Fire> {
        if !self.clock_due(r, now, local(r.since_ms)) {
            return None;
        }
        let at = now.date().and_time(r.clock()?);
        let late = (now - at).num_minutes() >= LATE_MIN;
        let wants_orders = p.per_order || !r.filters.is_empty();
        let mut found = Vec::new();
        if wants_orders && !late {
            // Not marked: tried again until the list can be read, or the time is long past.
            found = r.take(orders?, now.date());
        }
        self.of(r).day = Some(now.date());
        if wants_orders && !late && found.is_empty() {
            return None;
        }
        Some(Fire {
            id: format!("{}:{}:{}", r.id, r.since_ms, now.date()),
            process: p.name.clone(),
            skill: p.skill.clone(),
            auto: r.auto && !late,
            orders: found,
            per_order: p.per_order,
            why: if late {
                Why::Missed(r.time.trim().to_owned())
            } else {
                Why::Match
            },
        })
    }

    fn status(
        &mut self,
        p: &Process,
        r: &Rule,
        orders: Option<&BTreeMap<String, Order>>,
        today: NaiveDate,
    ) -> Vec<Fire> {
        let Some(orders) = orders else {
            return Vec::new();
        };
        let done = self.of(r);
        let first = !std::mem::replace(&mut done.looked, true);
        let mut fires = Vec::new();
        for (key, o) in orders.iter().filter(|(_, o)| r.matches(o, today)) {
            if !done.orders.insert(key.clone()) || first {
                continue;
            }
            fires.push(Fire {
                id: format!("{}:{}:{key}", r.id, r.since_ms),
                process: p.name.clone(),
                skill: p.skill.clone(),
                auto: r.auto,
                orders: vec![(key.clone(), o.code.clone())],
                per_order: p.per_order,
                why: Why::Match,
            });
        }
        fires
    }

    /// What a new order or a command from Teams should do. `None`: no process has a rule of
    /// this kind, so the switch in the settings alone decides.
    pub fn heard(
        &mut self,
        book: &Book,
        when: When,
        skill: Option<&str>,
        order: (&OrderRef, &Order),
        today: NaiveDate,
    ) -> Option<Vec<Fire>> {
        if !book.hears(when) {
            return None;
        }
        let key = order.0.key();
        let mut fires = Vec::new();
        for (p, r) in book.rules().filter(|(_, r)| r.when == when) {
            // A command names its own skill.
            if skill.is_some_and(|s| s != p.skill)
                || r.problem().is_some()
                || !r.matches(order.1, today)
            {
                continue;
            }
            // A command may be given again; an order is new once.
            if when == When::NewOrder && !self.of(r).orders.insert(key.clone()) {
                continue;
            }
            fires.push(Fire {
                id: format!("{}:{}:{key}", r.id, r.since_ms),
                process: p.name.clone(),
                skill: p.skill.clone(),
                auto: r.auto,
                orders: vec![(key.clone(), order.1.code.clone())],
                per_order: p.per_order,
                why: Why::Match,
            });
        }
        choose(&mut fires);
        Some(fires)
    }
}

/// One process opens an order once, whichever of its rules matched; two processes ask the user.
fn choose(fires: &mut Vec<Fire>) {
    let mut kept: Vec<Fire> = Vec::new();
    for mut f in fires.drain(..) {
        if f.orders.is_empty() || !f.per_order {
            kept.push(f);
            continue;
        }
        for k in kept
            .iter_mut()
            .filter(|k| k.per_order && k.process == f.process)
        {
            let auto = f.auto;
            let before = f.orders.len();
            f.orders.retain(|o| !k.orders.contains(o));
            // The rule that opens by itself wins over the one that asks.
            if f.orders.len() < before && auto && f.orders.is_empty() {
                k.auto = true;
            }
        }
        if !f.orders.is_empty() {
            kept.push(f);
        }
    }
    let wanted: Vec<(String, BTreeSet<String>)> = (kept.iter())
        .filter(|f| f.per_order)
        .map(|f| {
            let keys = f.orders.iter().map(|o| o.0.clone()).collect();
            (f.process.clone(), keys)
        })
        .collect();
    let mut out = Vec::new();
    for f in kept {
        let both = |key: &str| {
            f.per_order
                && (wanted.iter())
                    .any(|(process, keys)| *process != f.process && keys.contains(key))
        };
        let (asked, free): (Vec<_>, Vec<_>) = f.orders.iter().cloned().partition(|o| both(&o.0));
        if asked.is_empty() {
            out.push(f);
            continue;
        }
        if !free.is_empty() {
            out.push(Fire {
                orders: free,
                ..f.clone()
            });
        }
        out.push(Fire {
            id: format!("{}:chon", f.id),
            auto: false,
            orders: asked,
            why: Why::Both,
            ..f
        });
    }
    *fires = out;
}

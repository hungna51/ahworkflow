//! Runs the processes (G20 spec 20 to 33): looks at their rules, opens a session by itself where
//! that is on, else rings the bell, and says at which step the running sessions are.
//!
//! A session is work for the inbox of the orders: it waits there for a free place, and is still
//! there after a restart.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use ahw_core::assistant::session::{Line, SessionEvent as E};
use ahw_core::donai::inbox::{Delivery, Inbox, Job, Origin};
use ahw_core::donai::order::{OrderRef, chat_of};
use ahw_core::order_sync::Listed;
use ahw_core::quy_trinh::dieu_kien::{Book, Fire, Ledger, Order, Rule, When, Why, dir};
use ahw_core::quy_trinh::skill::Skill;
use ahw_core::quy_trinh::so_do::{Diagram, Step};
use ahw_core::store::write_atomic;
use chrono::{DateTime, Local, NaiveDateTime};
use dioxus::prelude::*;

use super::dieu_kien::Trial;
use crate::order_ai::intake::Plugin;
use crate::strings::t;

/// How often the rules are looked at.
pub const TICK: Duration = Duration::from_secs(5);
/// An order whose row cannot be read this many times is left out, so it does not hold the others.
const TRIES: u32 = 3;
/// Task a rule already said yes to, before the id it had.
const AGREED: &str = "qt:";
/// What a session writes when it begins a step.
const STEP: &str = "▶ Bước ";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn local(ms: u64) -> NaiveDateTime {
    DateTime::from_timestamp_millis(ms as i64)
        .unwrap_or_default()
        .with_timezone(&Local)
        .naive_local()
}

/// A line for the bell; with a fire, a click opens its session.
#[derive(Debug, Clone, PartialEq)]
pub struct Ring {
    pub title: String,
    pub words: String,
    pub fire: Option<Fire>,
}

type Orders = BTreeMap<String, Order>;
/// Reads the row of an order.
pub type Read<'a> = &'a dyn Fn(&OrderRef) -> Result<Order, String>;

#[derive(Default)]
struct Facts {
    /// By order: the version of its row and what it said. Kept on disk, so that a start does not
    /// read every order again.
    kept: Option<BTreeMap<String, (String, Order)>>,
    /// By order and version of its row: how often reading it failed.
    failed: BTreeMap<(String, String), u32>,
    ready: Option<Orders>,
    /// Somebody pressed "Chạy thử" though no rule needs the list.
    wanted: bool,
}

pub struct Rules {
    data_dir: PathBuf,
    skills_dir: PathBuf,
    /// The ledger is read, changed and written by two threads.
    ledger: Mutex<()>,
    facts: Mutex<Facts>,
    bell: Mutex<Vec<Ring>>,
    told: Mutex<String>,
}

/// What becomes of work Teams brought.
#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    /// No rule speaks of it: as before.
    Go,
    /// It left the inbox, for the bell or as other work.
    Taken,
}

impl Rules {
    pub fn new(data_dir: &Path, skills_dir: &Path) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            skills_dir: skills_dir.to_owned(),
            ledger: Mutex::default(),
            facts: Mutex::default(),
            bell: Mutex::default(),
            told: Mutex::default(),
        }
    }

    fn ring(&self, title: &str, words: String, fire: Option<Fire>) {
        lock(&self.bell).push(Ring {
            title: title.to_owned(),
            words,
            fire,
        });
    }

    /// The new lines for the bell, taken once.
    pub fn take_rings(&self) -> Vec<Ring> {
        std::mem::take(&mut lock(&self.bell))
    }

    /// A failure is told once, until another one or a success.
    fn tell(&self, why: &str) {
        let mut told = lock(&self.told);
        if *told != why {
            why.clone_into(&mut told);
            if !why.is_empty() {
                self.ring(t("qt.bell_problem"), why.to_owned(), None);
            }
        }
    }

    /// One look at the rules. `list` are the orders in work, `None` when they are not known.
    pub fn look(&self, list: Option<Vec<Listed>>, read: Read, now_ms: u64) {
        match self.look_now(list, read, now_ms) {
            Ok(()) => self.tell(""),
            Err(e) => self.tell(&e),
        }
    }

    fn look_now(&self, list: Option<Vec<Listed>>, read: Read, now_ms: u64) -> Result<(), String> {
        let book = Book::load(&self.data_dir)?;
        let wanted = lock(&self.facts).wanted;
        let orders = (book.wants_orders() || wanted)
            .then(|| self.know(list?, read))
            .flatten();
        let fires = {
            let _one = lock(&self.ledger);
            let old = Ledger::load(&self.data_dir)?;
            let mut ledger = old.clone();
            let fires = ledger.look(&book, orders.as_ref(), local(now_ms), local);
            // Written first: what cannot be written down would open again at every look.
            if ledger != old {
                ledger.save(&self.data_dir)?;
            }
            fires
        };
        for f in fires {
            self.fired(f, now_ms);
        }
        Ok(())
    }

    fn fired(&self, f: Fire, now_ms: u64) {
        if f.auto && f.why == Why::Match {
            match self.run(&f, "", now_ms) {
                Ok(_) => return,
                Err(e) => self.tell(&e),
            }
        }
        self.ring(&f.process, words_of(&f), Some(f.clone()));
    }

    /// What the rows of `list` say; only the rows that changed are read. `None`: Teams did not
    /// answer, so nothing is known of the whole.
    fn know(&self, list: Vec<Listed>, read: Read) -> Option<Orders> {
        let file = dir(&self.data_dir).join("don.json");
        let (mut kept, mut failed) = {
            let mut f = lock(&self.facts);
            let kept = f.kept.take().unwrap_or_else(|| {
                // Losing it only costs reading the rows again.
                (std::fs::read(&file).ok())
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or_default()
            });
            (kept, std::mem::take(&mut f.failed))
        };
        let (mut all, mut whole, mut changed) = (Orders::new(), true, false);
        for l in &list {
            let key = l.order.key();
            let version = (key.clone(), l.etag.clone());
            let known = kept.get(&key).filter(|(etag, _)| *etag == l.etag);
            let order = match known {
                Some((_, o)) => Some(o.clone()),
                // One failure in a look is enough: the others wait for the next.
                None if !whole => None,
                None if failed.get(&version).is_some_and(|n| *n >= TRIES) => {
                    kept.get(&key).map(|(_, o)| o.clone())
                }
                None => match read(&l.order) {
                    Ok(o) => {
                        failed.remove(&version);
                        kept.insert(key.clone(), (l.etag.clone(), o.clone()));
                        changed = true;
                        Some(o)
                    }
                    Err(e) => {
                        let n = failed.entry(version).or_default();
                        *n += 1;
                        if *n < TRIES {
                            whole = false;
                        }
                        eprintln!("rules: {}: {e}", l.code);
                        // What was known of it, with the status of now.
                        kept.get(&key).map(|(_, o)| o.clone())
                    }
                },
            };
            if let Some(o) = order {
                let status = l.status.clone();
                all.insert(key, Order { status, ..o });
            }
        }
        let before = kept.len();
        kept.retain(|key, _| list.iter().any(|l| l.order.key() == *key));
        if changed || kept.len() != before {
            let done = std::fs::create_dir_all(dir(&self.data_dir))
                .and_then(|()| write_atomic(&file, &serde_json::to_vec(&kept).unwrap_or_default()));
            if let Err(e) = done {
                eprintln!("rules: {e}");
            }
        }
        let mut f = lock(&self.facts);
        f.kept = Some(kept);
        f.failed = failed;
        if whole {
            f.ready = Some(all.clone());
        }
        whole.then_some(all)
    }

    /// Which orders `rules` match now. Nothing is opened.
    pub fn trial(&self, rules: &[Rule], now_ms: u64) -> Result<Trial, String> {
        let mut f = lock(&self.facts);
        f.wanted = true;
        let orders = (f.ready.as_ref()).ok_or_else(|| t("qt.try_wait").to_owned())?;
        let today = local(now_ms).date();
        Ok(Trial {
            seen: orders.len(),
            codes: (orders.values())
                .filter(|o| rules.iter().any(|r| r.matches(o, today)))
                .map(|o| o.code.clone())
                .collect(),
        })
    }

    /// The steps the session is asked to call out; empty when the diagram no longer tells of
    /// this text (spec 23a).
    fn note(&self, skill: &str) -> String {
        let Some(steps) = Skill::open(&self.skills_dir, skill)
            .ok()
            .and_then(|s| {
                let d = Diagram::load(s.folder()).ok()??;
                let still = |x: &Step| !x.source.is_empty() && s.text.contains(&x.source);
                (!d.stale(&s.text) || d.steps.iter().all(still)).then_some(d.steps)
            })
            .filter(|s| !s.is_empty())
        else {
            return String::new();
        };
        let list: Vec<String> = (steps.iter().enumerate())
            .map(|(i, s)| format!("{}. {}", i + 1, s.title))
            .collect();
        format!(
            "(AHW hiện bước đang làm cho người dùng xem. Khi bắt đầu mỗi bước, viết riêng một \
             dòng \"{STEP}<số>\". Không đổi cách làm theo skill. Các bước: {})",
            list.join("; ")
        )
    }

    /// Puts the sessions of `fire` in the inbox; `said` are words that came with it. How many.
    pub fn run(&self, fire: &Fire, said: &str, now_ms: u64) -> Result<usize, String> {
        let mut orders = fire.orders.clone();
        if matches!(fire.why, Why::Missed(_)) && orders.is_empty() {
            let book = Book::load(&self.data_dir)?;
            let f = lock(&self.facts);
            let none = Orders::new();
            let today = local(now_ms).date();
            if let Some(found) = book.missed(fire, f.ready.as_ref().unwrap_or(&none), today) {
                if f.ready.is_none() {
                    return Err(t("qt.try_wait").to_owned());
                }
                if found.is_empty() {
                    return Err(t("qt.run_none").to_owned());
                }
                orders = found;
            }
        }
        let note = self.note(&fire.skill);
        let text = |codes: &str| {
            let head = format!("/{} {codes}", fire.skill);
            [head.trim(), said.trim(), &note]
                .into_iter()
                .filter(|p| !p.is_empty())
                .collect::<Vec<_>>()
                .join("\n\n")
        };
        let work = |id: String, order: Option<OrderRef>, code: &str, text: String| Delivery {
            id: format!("{AGREED}{now_ms}:{id}"),
            job: match &order {
                // An order has one session: it goes on there.
                Some(o) if chat_of(&self.data_dir, o).is_some() => Job::Message,
                _ => Job::Start,
            },
            origin: Origin::Local,
            order,
            code: code.to_owned(),
            text,
            files: Vec::new(),
            sender_id: String::new(),
            at_ms: now_ms,
            not_before_ms: 0,
            started: false,
        };
        let inbox = Inbox::new(&self.data_dir);
        if !fire.per_order {
            let codes: Vec<&str> = orders.iter().map(|(_, c)| c.as_str()).collect();
            let name = fire.process.clone();
            inbox.push(work(
                fire.skill.clone(),
                None,
                &name,
                text(&codes.join(" ")),
            ))?;
            return Ok(1);
        }
        if orders.is_empty() {
            return Err(t("qt.run_none").to_owned());
        }
        for (key, code) in &orders {
            let order = OrderRef::from_key(key);
            inbox.push(work(key.clone(), order, code, text(code)))?;
        }
        Ok(orders.len())
    }

    /// What the rules say to work Teams brought (spec 25, 27, 31). The sender was checked when it
    /// came into the inbox.
    pub fn hear(
        &self,
        d: &Delivery,
        read: &dyn Fn() -> Result<Order, String>,
        now_ms: u64,
    ) -> Result<Heard, String> {
        let Some(order) = d.order.as_ref() else {
            return Ok(Heard::Go);
        };
        if d.origin != Origin::Teams || d.job != Job::Start || d.id.starts_with(AGREED) || d.started
        {
            return Ok(Heard::Go);
        }
        let book = Book::load(&self.data_dir)?;
        let when = if d.id.starts_with("giao:") {
            When::NewOrder
        } else {
            When::Command
        };
        if !book.hears(when) {
            return Ok(Heard::Go);
        }
        let (head, tail) = d.text.split_once('\n').unwrap_or((&d.text, ""));
        let named = (head.split_whitespace().next())
            .and_then(|w| w.strip_prefix('/'))
            .filter(|_| when == When::Command);
        let mut facts = read()?;
        if facts.code.is_empty() {
            facts.code.clone_from(&d.code);
        }
        let fires = {
            let _one = lock(&self.ledger);
            let mut ledger = Ledger::load(&self.data_dir)?;
            let today = local(now_ms).date();
            let fires = ledger
                .heard(&book, when, named, (order, &facts), today)
                .unwrap_or_default();
            ledger.save(&self.data_dir)?;
            fires
        };
        let inbox = Inbox::new(&self.data_dir);
        if fires.is_empty() {
            let words = t("qt.bell_unmatched").replace("{code}", &facts.code);
            self.ring(t("qt.bell_order"), words, None);
        }
        for f in fires {
            if f.auto && f.why == Why::Match {
                // Still of Teams: it does not start once the switch is off or the sender is off
                // the list.
                let note = self.note(&f.skill);
                let mut text = format!("/{} {}\n{tail}", f.skill, facts.code);
                if !note.is_empty() {
                    text = format!("{}\n\n{note}", text.trim_end());
                }
                inbox.push(Delivery {
                    id: format!("{AGREED}{}", d.id),
                    text: text.trim_end().to_owned(),
                    ..d.clone()
                })?;
            } else {
                self.ring(&f.process, words_of(&f), Some(f.clone()));
            }
        }
        inbox.done(&d.id)?;
        Ok(Heard::Taken)
    }
}

fn words_of(f: &Fire) -> String {
    let codes: Vec<&str> = f.orders.iter().map(|(_, c)| c.as_str()).collect();
    match &f.why {
        Why::Missed(time) => t("qt.bell_missed").replace("{time}", time),
        Why::Both => t("qt.bell_both").replace("{name}", &f.process),
        Why::Match if codes.is_empty() => t("qt.bell_time").to_owned(),
        Why::Match => t("qt.bell_match").to_owned(),
    }
    .replace("{code}", &codes.join(", "))
}

/// Looks at the rules as long as the app runs, on a thread of its own: reading the rows of many
/// orders takes a while.
pub fn start(rules: Arc<Rules>, plugin: impl Fn() -> Option<Plugin> + Send + 'static) {
    std::thread::spawn(move || {
        loop {
            let list = crate::order_beat::sync().and_then(|s| s.orders());
            let run = plugin();
            let read = |order: &OrderRef| {
                let (_, run) = (run.as_ref().filter(|(id, _)| *id == order.plugin))
                    .ok_or_else(|| t("donai.no_plugin").to_owned())?;
                ahw_core::donai::teams::Teams::new(Arc::clone(run), order.clone()).facts()
            };
            rules.look(list, &read, crate::order_beat::now_ms());
            std::thread::sleep(TICK);
        }
    });
}

/// A session that runs now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Live {
    pub skill: String,
    /// The order code, or the name of the chat.
    pub name: String,
    pub at: At,
}

/// What a session told of where it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct At {
    /// The number of the step it called out last.
    pub step: Option<usize>,
    /// The skills and subagents it called, newest last.
    pub called: Vec<String>,
}

impl At {
    /// The place of its step in `d`: what it said, else the last skill it called.
    pub fn place(&self, d: &Diagram) -> Option<usize> {
        let said = self.step.filter(|n| (1..=d.steps.len()).contains(n));
        said.map(|n| n - 1).or_else(|| {
            let id = &d.step_at(&self.called)?.id;
            d.steps.iter().position(|s| s.id == *id)
        })
    }
}

/// The number in a line that calls a step out.
fn called_out(line: &str) -> Option<usize> {
    let rest = &line[line.find(STEP)? + STEP.len()..];
    let end = rest
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse().ok()
}

/// How far the work is that a chat began last.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Track {
    pub skill: String,
    pub at: At,
    /// When each step was called out, the last time it was.
    pub begun: BTreeMap<usize, u64>,
    /// Every skill the chat ever began.
    pub skills: BTreeSet<String>,
}

impl Track {
    pub fn of(lines: &[Line]) -> Option<Self> {
        let mut now = None;
        for l in lines {
            Self::add(&mut now, l.time_ms, &l.event);
        }
        now
    }

    /// The same after one more message of the user.
    pub fn told(now: Option<Self>, text: &str) -> Option<Self> {
        let mut now = now;
        Self::add(&mut now, 0, &E::User { text: text.into() });
        now
    }

    fn add(now: &mut Option<Self>, time_ms: u64, e: &E) {
        match e {
            E::User { text } => {
                let head = text.split_whitespace().next().unwrap_or_default();
                if let Some(skill) = head.strip_prefix('/').filter(|s| !s.is_empty()) {
                    // After a limit or a restart the same command comes again; the work goes on.
                    let same = now.as_ref().is_some_and(|w| w.skill == skill);
                    if same && crate::order_ai::hub::goes_on(text) {
                        return;
                    }
                    let mut skills = now.take().map(|w| w.skills).unwrap_or_default();
                    skills.insert(skill.to_owned());
                    *now = Some(Self {
                        skill: skill.to_owned(),
                        skills,
                        ..Self::default()
                    });
                }
            }
            E::Assistant { text, .. } => {
                let Some(track) = now else { return };
                for n in text.lines().filter_map(called_out) {
                    track.at.step = Some(n);
                    track.begun.insert(n, time_ms);
                }
            }
            E::ToolCall { args, .. } => {
                let name = args["skill"].as_str().or(args["subagent_type"].as_str());
                if let (Some(track), Some(n)) = (now, name) {
                    track.at.called.push(n.to_owned());
                }
            }
            _ => {}
        }
    }
}

/// Where a line of the list leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spot {
    /// The session of an order, by its key.
    Order(String),
    /// A chat of the assistant.
    Chat(String),
    /// Nothing is open yet.
    None,
}

/// What a line of the list waits for (spec 24b).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Phase {
    /// The user, for this; a key of the strings.
    Asks(&'static str),
    /// Its turn is over. It waits for the user when the step is one that stops there.
    Ended,
    Runs,
    /// Its place in line.
    Queued(usize),
    /// The usage limit to open again, at this time.
    Later(u64),
    /// The user to press "Chạy": a rule matched. With the time of a turn that was missed.
    Matched(Option<String>),
}

/// An order, or a job of none, that runs or waits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// The same as long as it is the same line.
    pub id: String,
    pub live: Live,
    pub begun: BTreeMap<usize, u64>,
    pub spot: Spot,
    pub phase: Phase,
    /// The keys of the orders "Chạy" runs, for a match of orders.
    pub orders: BTreeSet<String>,
    /// What is lost when it is taken off the list; keys of the strings.
    pub lost: Vec<&'static str>,
    /// The statuses of the order on Lists, when they are known.
    pub status: Option<Vec<String>>,
}

impl Task {
    pub fn new(name: String, track: Track, spot: Spot, phase: Phase) -> Self {
        let id = match &spot {
            Spot::Order(at) | Spot::Chat(at) => at.clone(),
            Spot::None => name.clone(),
        };
        Self {
            id: format!("{}|{id}", track.skill),
            live: Live {
                skill: track.skill,
                name,
                at: track.at,
            },
            begun: track.begun,
            spot,
            phase,
            orders: BTreeSet::new(),
            lost: Vec::new(),
            status: None,
        }
    }

    /// The id of the match it is, for "Chạy".
    pub fn fire(&self) -> Option<&str> {
        self.id.strip_prefix(FIRE)
    }
}

const FIRE: &str = "fire:";

/// Adds what matched a rule and was not run (spec 24d). `begun` tells whether an order, by its key,
/// has a session of a skill already; `watched` are the keys of the orders in work, `None` when
/// they are not known.
pub fn add_matches<'a>(
    all: &mut Vec<Task>,
    fires: impl IntoIterator<Item = &'a Fire>,
    begun: impl Fn(&str, &str) -> bool,
    watched: Option<&BTreeSet<String>>,
) {
    for f in fires {
        let left: Vec<&(String, String)> = (f.orders.iter())
            .filter(|(key, _)| watched.is_none_or(|w| w.contains(key)))
            .filter(|(key, _)| !f.per_order || !begun(key, &f.skill))
            .collect();
        let id = format!("{FIRE}{}", f.id);
        if left.is_empty() && !f.orders.is_empty() || all.iter().any(|w| w.id == id) {
            continue;
        }
        let codes: Vec<&str> = left.iter().map(|(_, code)| code.as_str()).collect();
        let (name, orders) = if f.per_order && !left.is_empty() {
            let keys = left.iter().map(|(key, _)| key.clone()).collect();
            (codes.join(", "), keys)
        } else {
            (f.process.clone(), BTreeSet::new())
        };
        let missed = match &f.why {
            Why::Missed(time) => Some(time.clone()),
            Why::Match | Why::Both => None,
        };
        let track = Track {
            skill: f.skill.clone(),
            ..Track::default()
        };
        all.push(Task {
            id,
            orders,
            ..Task::new(name, track, Spot::None, Phase::Matched(missed))
        });
    }
}

/// Leaves in a match only the orders its line shows: the others have a session or are done.
pub fn keep_shown(fire: &mut Fire, shown: &BTreeSet<String>) {
    if fire.per_order && !shown.is_empty() {
        fire.orders.retain(|(key, _)| shown.contains(key));
    }
}

/// What runs and waits now, for the page.
#[derive(Clone, Copy)]
pub struct TaskNow(pub Signal<Vec<Task>>);

/// Runs a match of the list, by its id.
#[derive(Clone, Copy, PartialEq)]
pub struct RunMatch(pub Callback<String>);

/// Shows a chat of the assistant.
#[derive(Clone, Copy, PartialEq)]
pub struct OpenChat(pub Callback<String>);

#[cfg(test)]
mod tests {
    use super::*;
    use ahw_core::quy_trinh::dieu_kien::{Col, Filter, Op, Process};
    use ahw_core::quy_trinh::so_do::Step;
    use std::cell::RefCell;

    const NOW: u64 = 1_800_000_000_000;

    fn at_of(events: &[E]) -> Option<(String, At)> {
        let line = |e: &E| Line {
            time_ms: 0,
            event: e.clone(),
        };
        let lines: Vec<Line> = events.iter().map(line).collect();
        Track::of(&lines).map(|t| (t.skill, t.at))
    }

    struct Rig {
        dir: tempfile::TempDir,
        rules: Rules,
        reads: RefCell<Vec<String>>,
    }

    fn rule(id: &str, when: When, auto: bool) -> Rule {
        Rule {
            id: id.into(),
            when,
            time: String::new(),
            days: [false; 7],
            filters: vec![Filter {
                col: Col::Level,
                op: Op::UpTo,
                value: "3".into(),
            }],
            auto,
            since_ms: 0,
        }
    }

    fn listed(id: &str, status: &str) -> Listed {
        Listed {
            order: OrderRef {
                plugin: "teams".into(),
                source: "S".into(),
                id: id.into(),
            },
            code: format!("13{id}"),
            status: vec![status.into()],
            etag: status.into(),
        }
    }

    impl Rig {
        fn new(rules: Vec<Rule>, per_order: bool) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let mut book = Book {
                processes: vec![Process {
                    name: "Làm đơn".into(),
                    skill: "ohta-lamdon".into(),
                    per_order,
                    rules,
                }],
                ..Book::default()
            };
            let old = book.clone();
            book.save(dir.path(), &old, NOW).unwrap();
            let rules = Rules::new(dir.path(), &dir.path().join("skills"));
            Self {
                dir,
                rules,
                reads: RefCell::default(),
            }
        }

        /// The level of an order is the last digit of its id.
        fn look(&self, list: Option<Vec<Listed>>) {
            let read = |o: &OrderRef| {
                self.reads.borrow_mut().push(o.id.clone());
                let level = o.id.chars().last().and_then(|c| c.to_digit(10));
                match level {
                    Some(9) => Err("Teams không trả lời".to_owned()),
                    n => Ok(Order {
                        code: format!("13{}", o.id),
                        level: n.map(i64::from),
                        ..Order::default()
                    }),
                }
            };
            self.rules.look(list, &read, NOW);
        }

        fn work(&self) -> Vec<Delivery> {
            Inbox::new(self.dir.path()).pending()
        }
    }

    fn from_teams(id: &str, text: &str) -> Delivery {
        Delivery {
            id: id.into(),
            job: Job::Start,
            origin: Origin::Teams,
            order: Some(listed("1", "").order),
            code: "131".into(),
            text: text.into(),
            files: Vec::new(),
            sender_id: "po".into(),
            at_ms: NOW,
            not_before_ms: 0,
            started: false,
        }
    }

    fn easy() -> Result<Order, String> {
        Ok(Order {
            code: "131".into(),
            level: Some(1),
            ..Order::default()
        })
    }

    #[test]
    fn wf_90_a_new_match_rings_or_opens_by_its_switch_and_only_once() {
        for auto in [false, true] {
            let r = Rig::new(vec![rule("a", When::StatusChange, auto)], true);
            // What matches when the rule is set is not new.
            r.look(Some(vec![listed("1", "Đang check")]));
            assert!(r.work().is_empty() && r.rules.take_rings().is_empty());
            let now = vec![
                listed("1", "Đang check"),
                listed("2", "x"),
                listed("5", "x"),
            ];
            for _ in 0..2 {
                r.look(Some(now.clone()));
            }
            let (work, rings) = (r.work(), r.rules.take_rings());
            if auto {
                assert_eq!((work.len(), rings.len()), (1, 0));
                assert_eq!(work[0].text, "/ohta-lamdon 132");
                assert_eq!((work[0].job, work[0].origin), (Job::Start, Origin::Local));
            } else {
                assert_eq!((work.len(), rings.len()), (0, 1));
                let fire = rings[0].fire.clone().unwrap();
                assert!(rings[0].words.contains("132"));
                assert_eq!(r.rules.run(&fire, "", NOW), Ok(1));
                assert_eq!(r.work()[0].text, "/ohta-lamdon 132");
            }
            // A row that did not change is not read again.
            assert_eq!(*r.reads.borrow(), ["1", "2", "5"]);
        }
    }

    #[test]
    fn wf_91_a_row_that_cannot_be_read_holds_the_look_three_times_at_most() {
        let r = Rig::new(vec![rule("a", When::StatusChange, true)], true);
        let all = vec![listed("1", "x"), listed("19", "x")];
        for _ in 0..2 {
            r.look(Some(all.clone()));
            assert!(r.rules.trial(&[], NOW).is_err());
        }
        r.look(Some(all));
        let any = [rule("t", When::StatusChange, false)];
        assert_eq!(r.rules.trial(&any, NOW).unwrap().codes, ["131"]);
        assert!(r.work().is_empty());
        // A list that is not known changes nothing.
        r.look(None);
        assert_eq!(r.rules.trial(&any, NOW).unwrap().seen, 1);
    }

    #[test]
    fn wf_92_work_from_teams_follows_the_rules_of_its_kind() {
        let given = from_teams("giao:1", "/ohta-lamdon 131\n\nlàm sớm");
        let inbox = |r: &Rig| Inbox::new(r.dir.path());

        // No rule of this kind: as before.
        let r = Rig::new(Vec::new(), true);
        assert_eq!(r.rules.hear(&given, &easy, NOW), Ok(Heard::Go));

        // The switch is off: only the bell.
        let r = Rig::new(vec![rule("a", When::NewOrder, false)], true);
        inbox(&r).push(given.clone()).unwrap();
        assert_eq!(r.rules.hear(&given, &easy, NOW), Ok(Heard::Taken));
        assert!(r.work().is_empty());
        assert!(r.rules.take_rings()[0].fire.is_some());

        // On: it goes on as work of Teams, and is not asked about again.
        let r = Rig::new(vec![rule("a", When::NewOrder, true)], true);
        inbox(&r).push(given.clone()).unwrap();
        assert_eq!(r.rules.hear(&given, &easy, NOW), Ok(Heard::Taken));
        let work = r.work();
        assert_eq!((work.len(), work[0].origin), (1, Origin::Teams));
        assert_eq!(work[0].text, "/ohta-lamdon 131\n\nlàm sớm");
        assert_eq!(r.rules.hear(&work[0], &easy, NOW), Ok(Heard::Go));

        // An order no rule matches is told, not dropped in silence.
        let r = Rig::new(vec![rule("a", When::NewOrder, true)], true);
        inbox(&r).push(given.clone()).unwrap();
        let hard = || {
            easy().map(|o| Order {
                level: Some(5),
                ..o
            })
        };
        assert_eq!(r.rules.hear(&given, &hard, NOW), Ok(Heard::Taken));
        let rings = r.rules.take_rings();
        assert!(rings[0].fire.is_none() && rings[0].words.contains("131"));

        // Teams does not answer: it stays in the inbox.
        inbox(&r).push(given.clone()).unwrap();
        let lost = || Err("mất mạng".to_owned());
        assert!(r.rules.hear(&given, &lost, NOW).is_err());
        assert_eq!(r.work().len(), 1);
    }

    #[test]
    fn wf_93_a_broken_settings_file_opens_nothing_and_is_told_once() {
        let r = Rig::new(vec![rule("a", When::StatusChange, true)], true);
        std::fs::write(dir(r.dir.path()).join("quy-trinh.json"), "{").unwrap();
        for _ in 0..3 {
            r.look(Some(vec![listed("1", "x")]));
        }
        assert_eq!(r.rules.take_rings().len(), 1);
        assert!(r.work().is_empty());
    }

    #[test]
    fn wf_94_a_whole_job_is_one_session_of_no_order() {
        let r = Rig::new(Vec::new(), false);
        let fire = Fire {
            id: "a:0:x".into(),
            process: "Check hằng ngày".into(),
            skill: "ohta-check".into(),
            auto: false,
            orders: Vec::new(),
            per_order: false,
            why: Why::Match,
        };
        assert_eq!(r.rules.run(&fire, "", NOW), Ok(1));
        let work = r.work();
        assert_eq!(
            (work[0].order.clone(), work[0].text.as_str()),
            (None, "/ohta-check")
        );
    }

    #[test]
    fn wf_95_a_session_tells_its_step_or_it_is_not_known() {
        let user = |text: &str| E::User { text: text.into() };
        let says = |text: &str| E::Assistant {
            text: text.into(),
            tokens_in: 0,
            tokens_out: 0,
            cost: 0.0,
        };
        assert_eq!(at_of(&[user("chào")]), None);
        let begun = [user("/ohta-lamdon 131\n\nnote")];
        let (skill, at) = at_of(&begun).unwrap();
        assert_eq!((skill.as_str(), &at), ("ohta-lamdon", &At::default()));

        let step = |id: &str, skill: &str| Step {
            id: id.into(),
            title: id.into(),
            skills: vec![skill.into()],
            ..Step::default()
        };
        let d = Diagram::new("x", vec![step("doc", "ohta-doc"), step("ve", "ohta-ve")]).unwrap();
        assert_eq!(at.place(&d), None);

        let called = E::ToolCall {
            id: "1".into(),
            tool: "Skill".into(),
            args: serde_json::json!({ "skill": "ohta-ve" }),
            level: String::new(),
        };
        let mut all = vec![user("/ohta-lamdon 131"), called];
        assert_eq!(at_of(&all).unwrap().1.place(&d), Some(1));
        all.push(says("**▶ Bước 1**\nĐọc bản vẽ"));
        // An answer in between does not start anew.
        all.push(user("ok"));
        assert_eq!(at_of(&all).unwrap().1.place(&d), Some(0));
        // A number the diagram does not have is no step.
        all.push(says("▶ Bước 9"));
        assert_eq!(at_of(&all).unwrap().1.step, Some(9));
    }

    #[test]
    fn wf_108_the_time_of_a_step_is_the_last_one_told_since_the_skill_began() {
        let at = |time_ms, event| Line { time_ms, event };
        let user = |text: &str| E::User { text: text.into() };
        let says = |text: &str| E::Assistant {
            text: text.into(),
            tokens_in: 0,
            tokens_out: 0,
            cost: 0.0,
        };
        let mut all = vec![
            at(1, user("/ohta-doc 131")),
            at(2, says("▶ Bước 7")),
            at(3, user("/ohta-lamdon 131")),
            at(4, says("▶ Bước 1\nĐọc.\n▶ Bước 2")),
            at(5, says("▶ Bước 4")),
            at(6, says("▶ Bước 2")),
        ];
        let track = Track::of(&all).unwrap();
        assert_eq!(track.skill, "ohta-lamdon");
        assert_eq!(track.at.step, Some(2));
        assert_eq!(track.begun, BTreeMap::from([(1, 4), (2, 6), (4, 5)]));
        // A message that waits begins another skill anew, and an answer does not.
        let same = Track::told(Some(track.clone()), "ok, làm tiếp");
        assert_eq!(same.as_ref(), Some(&track));
        let other = Track::told(same, "/ohta-sua 131").unwrap();
        assert!(other.skill == "ohta-sua" && other.begun.is_empty());
        all.clear();
        assert_eq!(Track::of(&all), None);
    }

    #[test]
    fn wf_109_a_match_is_listed_until_its_order_has_a_session() {
        let fire = |id: &str, why: Why, orders: &[&str]| Fire {
            id: id.into(),
            skill: "s".into(),
            process: "Làm đơn".into(),
            per_order: !orders.is_empty(),
            orders: (orders.iter())
                .map(|k| ((*k).to_owned(), format!("ma-{k}")))
                .collect(),
            auto: false,
            why,
        };
        let track = Track {
            skill: "s".into(),
            ..Track::default()
        };
        let runs = Task::new("ma-a".into(), track, Spot::Order("a".into()), Phase::Runs);
        let fires = [
            fire("1", Why::Match, &["a"]),
            fire("2", Why::Match, &["b"]),
            fire("3", Why::Match, &["gone"]),
            fire("2", Why::Match, &["b"]),
            fire("4", Why::Missed("20:00".into()), &[]),
            // One of three is left.
            fire("5", Why::Match, &["a", "c", "gone"]),
        ];
        let begun = |key: &str, skill: &str| (key, skill) == ("a", "s");
        let known = BTreeSet::from(["a", "b", "c"].map(str::to_owned));
        let mut all = vec![runs.clone()];
        add_matches(&mut all, &fires, begun, Some(&known));
        let names: Vec<&str> = all.iter().map(|w| w.live.name.as_str()).collect();
        assert_eq!(names, ["ma-a", "ma-b", "Làm đơn", "ma-c"]);
        assert_eq!((all[0].fire(), all[1].fire()), (None, Some("2")));
        assert_eq!(all[2].phase, Phase::Matched(Some("20:00".into())));
        // "Chạy" runs what the line shows and nothing else.
        let mut five = fires[5].clone();
        keep_shown(&mut five, &all[3].orders);
        assert_eq!(five.orders, [("c".to_owned(), "ma-c".to_owned())]);
        // Without the list from Teams nothing is held back.
        let mut all = vec![runs];
        add_matches(&mut all, &fires, begun, None);
        assert_eq!(all.len(), 5);
    }

    #[test]
    fn wf_112_work_given_again_goes_on_from_its_step() {
        let user = |text: &str| E::User { text: text.into() };
        let step = |n: usize| E::Assistant {
            text: format!("▶ Bước {n}"),
            tokens_in: 0,
            tokens_out: 0,
            cost: 0.0,
        };
        let track = |events: &[E]| {
            let line = |(i, e): (usize, &E)| Line {
                time_ms: i as u64,
                event: e.clone(),
            };
            let lines: Vec<Line> = events.iter().enumerate().map(line).collect();
            Track::of(&lines).unwrap()
        };
        let mut events = vec![user("/ohta-lamdon 131"), step(1), step(5)];
        let late = Delivery {
            not_before_ms: 1,
            ..from_teams("a", "/ohta-lamdon 131")
        };
        let again = Delivery {
            started: true,
            ..from_teams("a", "/ohta-lamdon 131")
        };
        for d in [late, again] {
            events.push(user(&crate::order_ai::hub::words_of(&d)));
            assert_eq!(track(&events).at.step, Some(5));
        }
        events.push(step(6));
        let begun: Vec<usize> = track(&events).begun.into_keys().collect();
        assert_eq!(begun, [1, 5, 6]);
        // Another skill, or the same begun anew, starts from nothing; what was begun is kept.
        events.push(user("/ohta-check 131"));
        assert_eq!(track(&events).at.step, None);
        events.push(user("/ohta-lamdon 131"));
        let now = track(&events);
        assert_eq!((now.at.step, now.skills.len()), (None, 2));
    }

    #[test]
    fn wf_110_the_steps_are_asked_for_while_the_diagram_still_tells_of_the_skill() {
        let r = Rig::new(Vec::new(), true);
        let at = r.dir.path().join("skills").join("ohta-lamdon");
        std::fs::create_dir_all(&at).unwrap();
        let text = "---\nname: ohta-lamdon\ndescription: x\n---\nĐọc bản vẽ.\nVẽ tấm.\n";
        let write = |text: &str| std::fs::write(at.join("SKILL.md"), text).unwrap();
        write(text);
        let step = |id: &str, source: &str| Step {
            id: id.into(),
            title: id.into(),
            source: source.into(),
            ..Step::default()
        };
        let steps = vec![step("doc", "Đọc bản vẽ."), step("ve", "Vẽ tấm.")];
        let d = Diagram::new(text, steps).unwrap();
        d.save(&at).unwrap();
        assert!(r.rules.note("ohta-lamdon").contains("1. doc; 2. ve"));
        // A line about something else.
        write(&format!("{text}Đường dẫn máy này.\n"));
        assert!(r.rules.note("ohta-lamdon").contains("1. doc; 2. ve"));
        write(&text.replace("Vẽ tấm.", "Vẽ mọi tấm."));
        assert_eq!(r.rules.note("ohta-lamdon"), "");
    }
}

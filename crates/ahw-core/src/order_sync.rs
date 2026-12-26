//! The 60 second look at Teams (`docs/specs/mo-don-nhanh.md` A1, A2, A4, A5, A8, A9): what changed
//! since the last one, then the text, the pictures and the files of the orders that did, and once
//! in a while the folders whose time is over.
//!
//! [`OrderSync::look`] and [`OrderSync::text_step`] are called by one thread, the slow
//! [`OrderSync::media_step`] and [`OrderSync::clean`] by another, and the windows tell what they
//! read themselves. No lock is held while the plugin runs.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::donai::order::{OrderRef, safe_part};
use crate::donai::teams::{PluginRun, RunError};
use crate::order_copy::{
    COPY_DIR, Kind, MAX_KEPT, Part, account_of, dropped, fetched, forget, is_kept, load_part,
    mark_gone, missing_pictures, pictures_dir, plan, save_part, set_aside, target, views_dir,
};
use crate::store::write_atomic;

/// The states of an order in work: these are fetched before anybody opens them (A1).
pub const IN_WORK: [&str; 7] = [
    "Chưa triển khai",
    "Đang triển khai",
    "Câu hỏi - xác nhận",
    "Đang check",
    "Đang sửa",
    "Dữ liệu sửa đổi",
    "Liên lạc",
];
const STOPPED: &str = "STOP";
const COMPLETED: &str = "Đã hoàn thành";
/// With one of these and none of [`IN_WORK`] an order is over (G24 item 16).
const OVER: [&str; 3] = [COMPLETED, "Đã nhập giá", STOPPED];

fn in_work(status: &str) -> bool {
    IN_WORK.contains(&status)
}

pub fn is_done(status: &[String]) -> bool {
    status.iter().any(|s| OVER.contains(&s.as_str())) && !status.iter().any(|s| in_work(s))
}

/// The statuses of an order once the user marks it complete (G24 item 12).
pub fn completed(status: &[String]) -> Vec<String> {
    let mut all: Vec<String> = status.iter().filter(|s| !in_work(s)).cloned().collect();
    if !all.iter().any(|s| s == COMPLETED) {
        all.push(COMPLETED.to_owned());
    }
    all
}

const DAY: u64 = 86_400_000;
/// How long a folder stays after its order is over (A9).
const KEPT_FOR: u64 = 30 * DAY;
/// How far the clock of Teams may be behind this machine's.
const SKEW: u64 = 10 * 60_000;
const READ: Duration = Duration::from_secs(150);
const DOWNLOAD: Duration = Duration::from_secs(15 * 60);
const FIRST_WAIT: u64 = 60_000;
const LONGEST_WAIT: u64 = 3_600_000;
/// A picture or file Teams refuses this many times waits for the order to change.
const MAX_TRIES: u32 = 6;
const PICTURES_AT_ONCE: usize = 20;
const FILES_AT_ONCE: usize = 5;

/// An order that is in the store of finished orders.
#[derive(Debug, Clone, PartialEq)]
pub struct Stored {
    pub id: String,
    pub code: String,
    /// When it went in, in ms.
    pub at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// This part of the order is new: on this computer, or on Teams when its window is open.
    Changed { order: OrderRef, part: Part },
    /// For the user, once.
    Notice(String),
}

/// What the app gives.
pub trait Host: Send + Sync {
    fn now(&self) -> u64;
    /// The Teams plugin, by its id.
    fn plugin(&self) -> Option<(String, Arc<dyn PluginRun>)>;
    fn ai_busy(&self, order: &OrderRef) -> bool;
    fn is_open(&self, order: &OrderRef) -> bool;
    /// The orders of the store; an error when it cannot be asked.
    fn stored(&self) -> Result<Vec<Stored>, String>;
    /// Moves a file or folder to the recycle bin.
    fn trash(&self, path: &Path) -> io::Result<()>;
    fn tell(&self, event: Event);
}

/// Work that is not done yet.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Todo {
    doc: bool,
    files: bool,
    chat: bool,
    pictures: bool,
    /// The order's files, the chat's files.
    fetch_order: bool,
    fetch_chat: bool,
    /// Found by reading the whole list: newer work goes first.
    late: bool,
}

impl Todo {
    fn text(&self) -> Vec<Part> {
        [
            (Part::Doc, self.doc),
            (Part::Files, self.files),
            (Part::Chat, self.chat),
        ]
        .into_iter()
        .filter_map(|(p, on)| on.then_some(p))
        .collect()
    }

    fn set(&mut self, part: Part, on: bool) {
        match part {
            Part::Doc => self.doc = on,
            Part::Files => self.files = on,
            Part::Chat => self.chat = on,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Thread {
    id: String,
    #[serde(rename = "kenh")]
    channel: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Entry {
    code: String,
    status: Vec<String>,
    etag: String,
    threads: Vec<Thread>,
    /// Kept up to date; an order that was only looked at is not.
    followed: bool,
    viewed_at: Option<u64>,
    stop_at: Option<u64>,
    gone_at: Option<u64>,
    /// When it went into the store, or was first seen there.
    stored_at: Option<u64>,
    /// When it was last in work, or in the hands of the AI: the 30 days begin after it (A9).
    worked_at: Option<u64>,
    todo: Todo,
    /// Goes up with every new piece of work, so work that came while reading is not lost.
    #[serde(skip)]
    turn: u64,
}

impl Entry {
    fn in_work(&self) -> bool {
        self.status.iter().any(|s| in_work(s))
    }

    /// Until it is in the store (A1.4), again when it was taken back into work.
    fn live(&self) -> bool {
        self.followed && (self.in_work() || self.stored_at.is_none_or(|t| Some(t) < self.worked_at))
    }

    /// Its files too: a window that kept its text left them out, and reading the text again says
    /// nothing new then.
    fn ask_all(&mut self, late: bool) {
        self.ask_text(&Part::ALL, late);
        self.todo.fetch_order = true;
        self.todo.fetch_chat = true;
        self.todo.pictures = true;
    }

    fn ask_text(&mut self, parts: &[Part], late: bool) {
        // Work that waits already keeps the better place of the two.
        self.todo.late = late && (self.todo.late || self.todo.text().is_empty());
        for p in parts {
            self.todo.set(*p, true);
        }
        self.turn += 1;
    }
}

/// What is known of one list; kept next to its orders.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Ledger {
    account: String,
    delta: Option<String>,
    channels: BTreeMap<String, i64>,
    orders: BTreeMap<String, Entry>,
}

/// (plugin, source)
type ListKey = (String, String);

/// Open in a window, has pictures to fetch, just changed, its number: the greatest goes first.
type Place = (bool, bool, bool, u64);

#[derive(Default)]
struct State {
    lists: BTreeMap<ListKey, Ledger>,
    /// Microsoft, or this computer, asked for a pause until then.
    hold: u64,
    /// Nothing more of this kind before the next look.
    text_off: bool,
    media_off: bool,
    /// Per order and kind of work: how often it failed, and when to try again.
    failed: HashMap<(OrderRef, bool), (u32, u64)>,
    /// The accounts of the last look; `None` before the first.
    accounts: Option<Vec<String>>,
    /// The last look did not reach Teams.
    offline: bool,
    /// Every list was read at the last look.
    whole: bool,
    told_full: bool,
    told_trash: bool,
}

/// An order that is kept up to date, as the last look saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub order: OrderRef,
    pub code: String,
    pub status: Vec<String>,
    /// Changes with every change of its row.
    pub etag: String,
}

pub struct OrderSync {
    data_dir: PathBuf,
    host: Arc<dyn Host>,
    state: Mutex<State>,
}

/// An error of the plugin, as far as the beat has to tell them apart.
#[derive(Debug, PartialEq)]
enum Failure {
    /// Microsoft asked to wait this many ms.
    Wait(u64),
    /// The order was deleted, or this account may not see it.
    Gone,
    Other(String),
}

fn failure(why: &str) -> Failure {
    let wait = why
        .split_once("thử lại sau ")
        .and_then(|(_, r)| r.split(' ').next()?.parse::<u64>().ok());
    match wait {
        Some(s) => Failure::Wait(s * 1000),
        None if gone(why) => Failure::Gone,
        None => Failure::Other(why.to_owned()),
    }
}

/// Whether an error of `doc` says the order was deleted or may not be seen.
pub fn gone(why: &str) -> bool {
    why.trim_start().starts_with("Graph 404") || why.trim_start().starts_with("Graph 403")
}

fn disk_full(why: &str) -> bool {
    why.contains("os error 112") || why.contains("os error 39")
}

/// Teams answered and does not give this one: asking again and again is of no use.
fn refused(why: &str) -> bool {
    let code = why
        .trim_start()
        .strip_prefix("Graph 4")
        .map(|r| &r.as_bytes()[..r.len().min(2)]);
    code.is_some_and(|c| c != b"08" && c != b"29")
}

/// Another program holds the file.
fn locked(why: &str) -> bool {
    ["(os error 5)", "(os error 32)", "(os error 33)"]
        .iter()
        .any(|e| why.contains(e))
}

fn ask(
    run: &dyn PluginRun,
    command: &str,
    stdin: &Value,
    timeout: Duration,
) -> Result<Value, Failure> {
    let ran = run
        .run(&["tab", "cua-so-don", command], stdin, timeout)
        .map_err(|e| {
            Failure::Other(match e {
                RunError::Start(w) => w,
                RunError::Timeout => "plugin Teams không trả lời".into(),
            })
        })?;
    if ran.code != Some(0) {
        return Err(failure(ran.stderr.trim()));
    }
    serde_json::from_str(&ran.stdout).map_err(|e| Failure::Other(e.to_string()))
}

fn ids(v: &Value) -> impl Iterator<Item = &str> {
    v.as_array().into_iter().flatten().filter_map(Value::as_str)
}

impl OrderSync {
    pub fn new(data_dir: &Path, host: Arc<dyn Host>) -> Self {
        Self {
            data_dir: data_dir.to_owned(),
            host,
            state: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn list_dir(&self, key: &ListKey) -> PathBuf {
        (self.data_dir.join("don"))
            .join(safe_part(&key.0))
            .join(safe_part(&key.1))
    }

    fn list<'a>(&self, state: &'a mut State, key: &ListKey) -> &'a mut Ledger {
        state.lists.entry(key.clone()).or_insert_with(|| {
            fs::read(self.list_dir(key).join("_nhip.json"))
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_default()
        })
    }

    /// Losing it only costs reading the list again.
    fn keep(&self, key: &ListKey, ledger: &Ledger) {
        let dir = self.list_dir(key);
        let bytes = serde_json::to_vec(ledger).unwrap_or_default();
        if let Err(e) =
            fs::create_dir_all(&dir).and_then(|()| write_atomic(&dir.join("_nhip.json"), &bytes))
        {
            eprintln!("order sync: {e}");
        }
    }

    fn change<T>(&self, order: &OrderRef, f: impl FnOnce(&mut Entry) -> T) -> Option<T> {
        let key = (order.plugin.clone(), order.source.clone());
        let mut state = self.lock();
        let list = self.list(&mut state, &key);
        let out = f(list.orders.get_mut(&order.id)?);
        self.keep(&key, list);
        Some(out)
    }

    /// One look at Teams: which orders and chats changed. What to read then waits for
    /// [`Self::text_step`].
    pub fn look(&self) -> Result<(), String> {
        {
            let mut state = self.lock();
            if self.host.now() < state.hold {
                return Ok(());
            }
            state.text_off = false;
            state.media_off = false;
        }
        let done = self.look_at_all();
        let mut state = self.lock();
        state.whole = done == Ok(true);
        if done.is_err() {
            // Nothing else gets through either; no try is lost on it.
            state.text_off = true;
            state.media_off = true;
        } else if state.offline {
            // Back again: what failed meanwhile is made up for at once.
            state.failed.clear();
        }
        state.offline = done.is_err();
        done.map(|_| ())
    }

    /// The orders in work, once every list was read. A list that could not be read is `None`,
    /// never an empty one.
    pub fn orders(&self) -> Option<Vec<Listed>> {
        let state = self.lock();
        if !state.whole {
            return None;
        }
        let of = |(plugin, source): &ListKey, id: &String, e: &Entry| Listed {
            order: OrderRef {
                plugin: plugin.clone(),
                source: source.clone(),
                id: id.clone(),
            },
            code: e.code.clone(),
            status: e.status.clone(),
            etag: e.etag.clone(),
        };
        let all = state.lists.iter().flat_map(|(key, list)| {
            (list.orders.iter())
                .filter(|(_, e)| e.followed && e.gone_at.is_none())
                .map(move |(id, e)| of(key, id, e))
        });
        Some(all.collect())
    }

    /// Whether every list was read.
    fn look_at_all(&self) -> Result<bool, String> {
        let (plugin, run) = self.host.plugin().ok_or("không có plugin Teams")?;
        let who = ask(&*run, "dang-dung", &json!({}), READ).map_err(|e| self.wait(e))?;
        let accounts: Vec<String> = ids(&who["cac_id"]).map(str::to_owned).collect();
        self.forget_others(&plugin, accounts);
        let account = account_of(&who);
        if account.is_empty() {
            return Ok(false);
        }
        // One list that cannot be read does not hold the others.
        let mut done = Vec::new();
        for source in ids(&who["nguon"]) {
            done.push(self.look_at((plugin.clone(), source.to_owned()), account, &*run));
        }
        if done.iter().any(Result::is_ok) {
            for e in done.iter().filter_map(|d| d.as_ref().err()) {
                eprintln!("order sync: {e}");
            }
            return Ok(done.iter().all(Result::is_ok));
        }
        done.into_iter().next().unwrap_or(Ok(())).map(|()| false)
    }

    /// Keeps the pause Microsoft asked for; the text of the error for the log.
    fn wait(&self, e: Failure) -> String {
        match e {
            Failure::Wait(ms) => {
                let mut state = self.lock();
                state.hold = state.hold.max(self.host.now() + ms);
                format!("Microsoft bảo chờ {} giây", ms / 1000)
            }
            Failure::Gone => "không còn, hoặc không có quyền xem".into(),
            Failure::Other(why) => why,
        }
    }

    /// Accounts that signed out leave no text behind (A9.5).
    fn forget_others(&self, plugin: &str, accounts: Vec<String>) {
        if self.lock().accounts.as_ref() == Some(&accounts) {
            return;
        }
        let dirs = |p: &Path| -> Vec<PathBuf> {
            (fs::read_dir(p).into_iter().flatten().flatten())
                .map(|e| e.path())
                .collect()
        };
        let views = views_dir(&self.data_dir, plugin);
        for file in dirs(&views).iter().flat_map(|d| dirs(d)) {
            let theirs = accounts
                .iter()
                .any(|a| crate::order_copy::load_copy(&file, a).is_some());
            if !theirs {
                let _ = fs::remove_file(file);
            }
        }
        for source in dirs(&self.data_dir.join("don").join(safe_part(plugin))) {
            if source != views {
                dirs(&source).iter().for_each(|o| forget(o, &accounts));
            }
        }
        self.lock().accounts = Some(accounts);
    }

    /// The orders that have a folder already, from work of the AI before.
    fn on_disk(&self, key: &ListKey) -> BTreeSet<String> {
        (fs::read_dir(self.list_dir(key))
            .into_iter()
            .flatten()
            .flatten())
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        .collect()
    }

    fn look_at(&self, key: ListKey, account: &str, run: &dyn PluginRun) -> Result<(), String> {
        let now = self.host.now();
        let on_disk = self.on_disk(&key);
        let stdin = {
            let mut state = self.lock();
            let list = self.list(&mut state, &key);
            if list.account != account {
                // Another account sees other things: everything is read again for it.
                list.account = account.to_owned();
                list.delta = None;
                list.channels.clear();
                for e in list.orders.values_mut() {
                    e.etag.clear();
                    e.threads.clear();
                }
            }
            for (id, e) in &mut list.orders {
                if e.in_work() && e.followed {
                    e.worked_at = Some(now);
                } else if self.host.ai_busy(&order_of(&key, id)) {
                    // An old order the AI works on is in work again.
                    let was_live = e.live();
                    e.followed = true;
                    e.worked_at = Some(now);
                    if !was_live {
                        e.ask_all(false);
                    }
                }
            }
            let used: BTreeSet<&String> = (list.orders.values().filter(|e| e.live()))
                .flat_map(|e| e.threads.iter().map(|t| &t.channel))
                .collect();
            let channels: BTreeMap<&String, i64> = used
                .into_iter()
                .filter_map(|c| Some((c, *list.channels.get(c)?)))
                .collect();
            let known: BTreeSet<&String> = list.orders.keys().chain(&on_disk).collect();
            json!({
                "nguon": key.1,
                "trang_thai": IN_WORK,
                "can": if list.delta.is_none() { json!(known) } else { json!([]) },
                "delta": list.delta,
                "kenh": channels,
            })
        };
        let answer = ask(run, "doi", &stdin, READ).map_err(|e| self.wait(e))?;
        if account_of(&answer) != account {
            return Err("tài khoản vừa đổi".into());
        }

        let whole = answer["day_du"] == true;
        let mut left = Vec::new();
        let mut state = self.lock();
        let list = self.list(&mut state, &key);
        for row in answer["don"].as_array().into_iter().flatten() {
            let Some(id) = row["id"].as_str() else {
                continue;
            };
            let status: Vec<String> = ids(&row["trang_thai"]).map(str::to_owned).collect();
            let work = status.iter().any(|s| IN_WORK.contains(&s.as_str()));
            let known = list.orders.contains_key(id);
            if !known && !work && !(whole && on_disk.contains(id)) {
                continue;
            }
            let e = list.orders.entry(id.to_owned()).or_default();
            let was_live = known && e.live();
            e.followed |= work || !known;
            e.status = status;
            row["ma"]
                .as_str()
                .unwrap_or_default()
                .clone_into(&mut e.code);
            let stopped = !work && e.status.iter().any(|s| s == STOPPED);
            e.stop_at = stopped.then(|| e.stop_at.unwrap_or(now));
            let etag = row["etag"].as_str().unwrap_or_default();
            let changed = e.etag != etag || etag.is_empty();
            etag.clone_into(&mut e.etag);
            let threads: Vec<Thread> =
                serde_json::from_value(row["chuoi"].clone()).unwrap_or_default();
            let moved = e.threads != threads;
            e.threads = threads;
            for t in &e.threads {
                // From before the chat is read, so nothing written meanwhile is missed.
                (list.channels.entry(t.channel.clone())).or_insert(now.saturating_sub(SKEW) as i64);
            }
            if !e.live() {
                continue;
            }
            if changed {
                e.gone_at = None;
            }
            if !was_live {
                e.ask_all(whole);
            } else if changed {
                e.ask_text(&[Part::Doc, Part::Files], whole);
                if moved {
                    e.ask_text(&[Part::Chat], whole);
                }
            }
        }
        for id in ids(&answer["xoa"]) {
            if !list.orders.contains_key(id) && !on_disk.contains(id) {
                continue;
            }
            let e = list.orders.entry(id.to_owned()).or_insert_with(|| Entry {
                followed: true,
                ..Entry::default()
            });
            e.gone_at.get_or_insert(now);
            e.todo = Todo::default();
            left.push(id.to_owned());
        }
        for t in answer["chuoi_moi"].as_array().into_iter().flatten() {
            for e in list.orders.values_mut() {
                if e.live() && e.threads.iter().any(|x| t["id"] == x.id.as_str()) {
                    e.ask_text(&[Part::Chat], false);
                }
            }
        }
        for (id, at) in answer["kenh"].as_object().into_iter().flatten() {
            if let Some(at) = at.as_i64() {
                list.channels.insert(id.clone(), at);
            }
        }
        if let Some(d) = answer["delta"].as_str() {
            list.delta = Some(d.to_owned());
        }
        self.keep(&key, list);
        if let Some(s) = answer["cho"].as_u64() {
            state.hold = state.hold.max(now + s * 1000);
        }
        drop(state);
        for id in left {
            self.hide(&order_of(&key, &id));
        }
        Ok(())
    }

    /// Its window shows nothing old any more (A8).
    fn hide(&self, order: &OrderRef) {
        let folder = order.folder(&self.data_dir);
        if folder.is_dir()
            && let Err(e) = mark_gone(&folder)
        {
            eprintln!("order sync: {e}");
        }
        self.changed(order, Part::Doc);
    }

    fn changed(&self, order: &OrderRef, part: Part) {
        self.host.tell(Event::Changed {
            order: order.clone(),
            part,
        });
    }

    /// The next order with work of a kind, its account and that work.
    fn next(&self, media: bool) -> Option<(OrderRef, String, Entry)> {
        let now = self.host.now();
        let state = self.lock();
        if now < state.hold
            || (if media {
                state.media_off
            } else {
                state.text_off
            })
        {
            return None;
        }
        let mut best: Option<(Place, OrderRef, &String, &Entry)> = None;
        for (key, list) in &state.lists {
            for (id, e) in &list.orders {
                let t = &e.todo;
                let any = if media {
                    t.pictures || t.fetch_order || t.fetch_chat
                } else {
                    t.doc || t.files || t.chat
                };
                if !any || !e.live() {
                    continue;
                }
                let order = order_of(key, id);
                let waits = state.failed.get(&(order.clone(), media));
                if waits.is_some_and(|(_, until)| now < *until) {
                    continue;
                }
                let place = (
                    self.host.is_open(&order),
                    media && t.pictures,
                    !t.late,
                    id.parse().unwrap_or_default(),
                );
                if best.as_ref().is_none_or(|b| place > b.0) {
                    best = Some((place, order, &list.account, e));
                }
            }
        }
        best.map(|(_, o, a, e)| (o, a.clone(), e.clone()))
    }

    /// Remembers that the work of `order` failed; returns how often it did in a row. `soon`: it
    /// only waits for the AI or another program, so every beat tries.
    fn failed(&self, order: &OrderRef, media: bool, soon: bool) -> u32 {
        let now = self.host.now();
        let mut state = self.lock();
        let f = state.failed.entry((order.clone(), media)).or_default();
        let wait = if soon {
            FIRST_WAIT
        } else {
            f.0 += 1;
            (FIRST_WAIT << (f.0 - 1).min(6)).min(LONGEST_WAIT)
        };
        // A little early, so a beat that is due then does not miss it.
        f.1 = now + wait - FIRST_WAIT / 2;
        f.0
    }

    fn worked(&self, order: &OrderRef, media: bool) {
        self.lock().failed.remove(&(order.clone(), media));
    }

    fn run_of(&self, order: &OrderRef) -> Option<Arc<dyn PluginRun>> {
        (self.host.plugin())
            .filter(|(id, _)| *id == order.plugin)
            .map(|(_, run)| run)
    }

    /// Reads the text of one order that changed. `false`: nothing to do now.
    pub fn text_step(&self) -> bool {
        let Some((order, account, entry)) = self.next(false) else {
            return false;
        };
        let parts = entry.todo.text();
        if self.host.is_open(&order) {
            // Its window reads it, and says so when it did. One that closes first leaves it to us.
            self.failed(&order, false, true);
            parts.iter().for_each(|p| self.changed(&order, *p));
            return true;
        }
        let Some(run) = self.run_of(&order) else {
            self.lock().text_off = true;
            return false;
        };
        let folder = order.folder(&self.data_dir);
        let run = &*run;
        let answers: Vec<(Part, Result<Value, Failure>)> = std::thread::scope(|s| {
            let asked: Vec<_> = parts
                .iter()
                .map(|&part| {
                    let mut stdin = json!({ "nguon": order.source, "don": order.id });
                    let command = match part {
                        Part::Doc => "doc",
                        Part::Files => "tep-ds",
                        Part::Chat => {
                            stdin["anh"] = false.into();
                            stdin["thu_muc_anh"] =
                                pictures_dir(&folder).to_string_lossy().into_owned().into();
                            "chat-doc"
                        }
                    };
                    (part, s.spawn(move || ask(run, command, &stdin, READ)))
                })
                .collect();
            asked
                .into_iter()
                .map(|(p, t)| {
                    let r = t.join();
                    (
                        p,
                        r.unwrap_or_else(|_| Err(Failure::Other("lỗi trong".into()))),
                    )
                })
                .collect()
        });

        if answers.contains(&(Part::Doc, Err(Failure::Gone))) {
            let now = self.host.now();
            self.change(&order, |e| {
                e.gone_at.get_or_insert(now);
                e.todo = Todo {
                    doc: true,
                    files: true,
                    chat: true,
                    late: true,
                    ..Todo::default()
                };
            });
            self.hide(&order);
            // Asked again from time to time: the right to see it may come back.
            self.failed(&order, false, false);
            return true;
        }
        let mut done = Vec::new();
        let mut any = false;
        for (part, answer) in answers {
            match answer {
                Ok(v) if account_of(&v) == account => {
                    any = true;
                    let new = !is_kept(&folder, part, &v);
                    match save_part(&folder, part, &v, self.host.now()) {
                        Ok(()) => done.push((part, new, v)),
                        Err(e) => self.no_room(&e.to_string()),
                    }
                }
                // The next look sees the other account.
                Ok(_) => {}
                Err(e) => {
                    eprintln!("order sync {}: {}", order.id, self.wait(e));
                }
            }
        }
        let whole = done.len() == parts.len();
        self.change(&order, |e| {
            for (part, new, v) in &done {
                // Changed again meanwhile: read again.
                e.todo.set(*part, e.turn != entry.turn);
                e.took(*part, *new, v);
            }
        });
        for (part, new, _) in &done {
            if *new {
                self.changed(&order, *part);
            }
        }
        if whole {
            self.worked(&order, false);
        } else {
            self.failed(&order, false, false);
            if !any {
                // Most likely no network: the others would only fail too.
                self.lock().text_off = true;
            }
        }
        true
    }

    fn no_room(&self, why: &str) {
        eprintln!("order sync: {why}");
        if disk_full(why) {
            let mut state = self.lock();
            state.media_off = true;
            if !std::mem::replace(&mut state.told_full, true) {
                drop(state);
                self.host.tell(Event::Notice(
                    "Ổ đĩa đầy: AHW ngừng tải sẵn ảnh và tệp của đơn. Đơn vẫn mở và cập nhật được."
                        .into(),
                ));
            }
        }
    }

    /// Fetches the pictures, or else the files, of one order. `false`: nothing to do now.
    pub fn media_step(&self) -> bool {
        let Some((order, account, entry)) = self.next(true) else {
            return false;
        };
        let Some(run) = self.run_of(&order) else {
            self.lock().media_off = true;
            return false;
        };
        if entry.todo.pictures {
            self.fetch_pictures(&order, &account, &entry, &*run);
        } else {
            self.fetch_files(&order, &account, &entry, &*run);
        }
        true
    }

    /// Runs `jobs`; the answer to each. `None` when none of them ran.
    fn download(
        &self,
        order: &OrderRef,
        jobs: Vec<Value>,
        run: &dyn PluginRun,
    ) -> Option<Vec<Value>> {
        let stdin = json!({ "nguon": order.source, "toi_da": MAX_KEPT, "viec": jobs });
        match ask(run, "tai", &stdin, DOWNLOAD) {
            Ok(mut v) => {
                if let Some(s) = v["cho"].as_u64() {
                    self.wait(Failure::Wait(s * 1000));
                }
                match v["ket_qua"].take() {
                    Value::Array(r) if r.len() == jobs_len(&stdin) => Some(r),
                    _ => None,
                }
            }
            Err(e) => {
                eprintln!("order sync {}: {}", order.id, self.wait(e));
                None
            }
        }
    }

    fn fetch_pictures(&self, order: &OrderRef, account: &str, entry: &Entry, run: &dyn PluginRun) {
        let folder = order.folder(&self.data_dir);
        let lacking = load_part(&folder, Part::Chat, account)
            .map(|c| missing_pictures(&c.data))
            .unwrap_or_default();
        let mut trouble = false;
        // Not Teams' last word on it: tried until it works.
        let mut later = false;
        let mut came = false;
        for some in lacking.chunks(PICTURES_AT_ONCE) {
            let jobs = some
                .iter()
                .map(|p| json!({ "loai": "anh", "url": p.url, "dich": p.to }))
                .collect();
            let Some(results) = self.download(order, jobs, run) else {
                trouble = true;
                later = true;
                break;
            };
            for r in &results {
                match r["loi"].as_str() {
                    None => came = true,
                    Some(why) => {
                        trouble = true;
                        later |= !refused(why);
                        self.no_room(why);
                    }
                }
            }
            let state = self.lock();
            if state.media_off || self.host.now() < state.hold {
                trouble = true;
                later = true;
                break;
            }
        }
        if came {
            self.changed(order, Part::Chat);
        }
        let again = trouble && (self.failed(order, true, false) < MAX_TRIES || later);
        if !trouble {
            self.worked(order, true);
        }
        self.change(order, |e| {
            e.todo.pictures = again || e.turn != entry.turn && e.todo.pictures;
        });
    }

    fn fetch_files(&self, order: &OrderRef, account: &str, entry: &Entry, run: &dyn PluginRun) {
        let folder = order.folder(&self.data_dir);
        let part = |on: bool, p| {
            on.then(|| load_part(&folder, p, account))
                .flatten()
                .map(|c| c.data)
        };
        let files = part(entry.todo.fetch_order, Part::Files);
        let chat = part(entry.todo.fetch_chat, Part::Chat);
        let plan = plan(&folder, files.as_ref(), chat.as_ref());
        let mut waits = false;
        let mut trouble = false;
        // Not Teams' last word on it: tried until it works.
        let mut later = false;
        let mut came = false;
        // While the AI works on them nothing under its hands changes (A5.3); a new file may come.
        let hands_off = |path: &Path| path.exists() && self.host.ai_busy(order);
        let todo: Vec<_> = (plan.fetch.iter())
            .filter(|w| {
                let wait = hands_off(&target(&folder, w));
                waits |= wait;
                !wait
            })
            .collect();
        'all: for some in todo.chunks(FILES_AT_ONCE) {
            let some: Vec<_> = (some.iter())
                .filter(|w| {
                    let wait = hands_off(&target(&folder, w));
                    waits |= wait;
                    !wait
                })
                .filter_map(|w| match set_aside(&folder, w) {
                    Ok(old) => Some((w, old)),
                    Err(e) => {
                        trouble = true;
                        later = true;
                        self.no_room(&e.to_string());
                        None
                    }
                })
                .collect();
            let jobs: Vec<Value> = some
                .iter()
                .map(|(w, _)| {
                    let to = target(&folder, w).to_string_lossy().into_owned();
                    match w.kind {
                        Kind::Order => json!({ "loai": "don", "duong_dan": w.key, "dich": to }),
                        Kind::Chat => {
                            json!({ "loai": "chat", "url": w.key, "dich": to, "dau": w.mark })
                        }
                    }
                })
                .collect();
            if jobs.is_empty() {
                continue;
            }
            let results = self.download(order, jobs, run);
            for (w, old) in &some {
                let Some(old) = old else { continue };
                // What somebody put there under the name of a file of the order goes to the bin.
                if fs::read(old).ok() == fs::read(target(&folder, w)).ok() {
                    let _ = fs::remove_file(old);
                } else if let Err(e) = self.host.trash(old) {
                    eprintln!("order sync {}: {e}", order.id);
                }
            }
            let Some(results) = results else {
                trouble = true;
                later = true;
                break;
            };
            for ((w, _), r) in some.iter().zip(&results) {
                if let Some(why) = r["loi"].as_str() {
                    if locked(why) {
                        waits = true;
                    } else if w.kind == Kind::Chat && gone(why) {
                        // The message still names a file that is no longer there.
                    } else {
                        trouble = true;
                        later |= !refused(why);
                        self.no_room(why);
                    }
                } else if r["qua_lon"] != true {
                    let new = r["khong_doi"] != true;
                    came |= new;
                    let (mark, size) = (r["dau"].as_str(), r["kich_thuoc"].as_u64());
                    let kept = fetched(
                        &folder,
                        w,
                        mark.unwrap_or_default(),
                        size.unwrap_or_default(),
                        self.host.now(),
                        new,
                    );
                    if let Err(e) = kept {
                        trouble = true;
                        later = true;
                        self.no_room(&e.to_string());
                    }
                }
            }
            let state = self.lock();
            if state.media_off || self.host.now() < state.hold {
                trouble = true;
                later = true;
                break 'all;
            }
        }
        for k in &plan.drop {
            let path = k.name.split('/').fold(folder.clone(), |p, n| p.join(n));
            if hands_off(&path) {
                waits = true;
                continue;
            }
            if path.exists()
                && let Err(e) = self.host.trash(&path)
            {
                eprintln!("order sync {}: {e}", order.id);
                waits = true;
                continue;
            }
            came = true;
            if let Err(e) = dropped(&folder, k) {
                eprintln!("order sync {}: {e}", order.id);
            }
        }
        // Also when files wait for the AI: the window says so at once.
        if came || waits {
            self.changed(order, Part::Files);
        }
        let again = if trouble {
            self.failed(order, true, false) < MAX_TRIES || later || waits
        } else if waits {
            self.failed(order, true, true);
            true
        } else {
            self.worked(order, true);
            false
        };
        if !trouble && !waits && came {
            self.lock().told_full = false;
        }
        self.change(order, |e| {
            let newer = e.turn != entry.turn;
            e.todo.fetch_order = entry.todo.fetch_order && again || newer && e.todo.fetch_order;
            e.todo.fetch_chat = entry.todo.fetch_chat && again || newer && e.todo.fetch_chat;
        });
    }

    pub fn ai_busy(&self, order: &OrderRef) -> bool {
        self.host.ai_busy(order)
    }

    // What the windows say.

    /// The window of `order` was opened.
    pub fn viewed(&self, order: &OrderRef, code: &str) {
        let key = (order.plugin.clone(), order.source.clone());
        let now = self.host.now();
        let mut state = self.lock();
        let list = self.list(&mut state, &key);
        let e = list.orders.entry(order.id.clone()).or_default();
        e.viewed_at = Some(now);
        if !code.is_empty() {
            code.clone_into(&mut e.code);
        }
        self.keep(&key, list);
    }

    /// The window of `order` read and kept `part`: only its pictures and files are left to do.
    pub fn saved(&self, order: &OrderRef, part: Part, answer: &Value) {
        self.change(order, |e| {
            e.todo.set(part, false);
            if part == Part::Doc {
                e.gone_at = None;
            }
            if e.followed {
                e.turn += 1;
                e.took(part, true, answer);
            }
        });
        self.worked(order, false);
        self.worked(order, true);
    }

    /// The window of `order` read `part`, and it says nothing new.
    pub fn same(&self, order: &OrderRef, part: Part) {
        self.change(order, |e| e.todo.set(part, false));
    }

    /// The window of `order` was told that it was deleted, or may not be seen.
    pub fn gone(&self, order: &OrderRef) {
        let now = self.host.now();
        self.change(order, |e| {
            e.gone_at.get_or_insert(now);
        });
        let folder = order.folder(&self.data_dir);
        if folder.is_dir()
            && let Err(e) = mark_gone(&folder)
        {
            eprintln!("order sync: {e}");
        }
    }

    // Cleaning.

    /// Puts away what is over (A9). Does nothing when the store cannot be asked.
    pub fn clean(&self) {
        let stored = match self.host.stored() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("order sync: {e}");
                return;
            }
        };
        let now = self.host.now();
        let over = |at: Option<u64>| at.is_some_and(|t| now.saturating_sub(t) >= KEPT_FOR);
        // (order, what of it, the time it is due by)
        let mut due: Vec<(OrderRef, bool)> = Vec::new();
        {
            let mut state = self.lock();
            let keys: Vec<ListKey> = state.lists.keys().cloned().collect();
            for key in keys {
                let list = self.list(&mut state, &key);
                for (id, e) in &mut list.orders {
                    let found = (stored.iter())
                        .find(|s| s.id == *id && (e.code.is_empty() || s.code == e.code));
                    e.stored_at = found.map(|s| s.at.or(e.stored_at).unwrap_or(now));
                    let rests = e.worked_at.is_none_or(|t| over(Some(t)));
                    let whole = e.followed
                        && !e.in_work()
                        && rests
                        && (over(e.stored_at) || over(e.stop_at) || over(e.gone_at))
                        // An order that is gone has no state any more.
                        || e.followed && over(e.gone_at);
                    if whole || !e.followed && over(e.viewed_at) {
                        due.push((order_of(&key, id), whole));
                    }
                }
                self.keep(&key, list);
            }
        }
        for (order, whole) in due {
            if self.host.is_open(&order) || self.host.ai_busy(&order) {
                continue;
            }
            let folder = order.folder(&self.data_dir);
            let path = if whole {
                folder.clone()
            } else {
                folder.join(COPY_DIR)
            };
            if path.exists()
                && let Err(e) = self.host.trash(&path)
            {
                eprintln!("order sync {}: {e}", order.id);
                if !std::mem::replace(&mut self.lock().told_trash, true) {
                    self.host.tell(Event::Notice(format!(
                        "Không đưa được thư mục đơn cũ vào Thùng rác, nên giữ nguyên: {}",
                        path.display()
                    )));
                }
                continue;
            }
            // Only when nothing else is in it.
            let _ = fs::remove_dir(&folder);
            let key = (order.plugin.clone(), order.source.clone());
            let mut state = self.lock();
            let list = self.list(&mut state, &key);
            list.orders.remove(&order.id);
            self.keep(&key, list);
        }
    }
}

fn order_of(key: &ListKey, id: &str) -> OrderRef {
    OrderRef {
        plugin: key.0.clone(),
        source: key.1.clone(),
        id: id.to_owned(),
    }
}

fn jobs_len(stdin: &Value) -> usize {
    stdin["viec"].as_array().map_or(0, Vec::len)
}

impl Entry {
    /// What a part that was just read leaves to fetch.
    fn took(&mut self, part: Part, new: bool, answer: &Value) {
        match part {
            Part::Doc => self.gone_at = None,
            Part::Files => self.todo.fetch_order |= new,
            Part::Chat => {
                self.todo.fetch_chat |= new;
                self.todo.pictures |= !missing_pictures(answer).is_empty();
            }
        }
    }
}

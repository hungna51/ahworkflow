//! The 60 second look at Teams in the running app (`docs/specs/mo-don-nhanh.md` A4): its two
//! threads, what the windows hear of it, and the copies the Orders tab starts from.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use ahw_core::catalog::{SystemTrash, Trash};
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::teams::{PluginRun, SystemPlugin};
use ahw_core::order_copy::{self, Part, account_of, load_copy, save_copy, view_file, view_of};
use ahw_core::order_sync::{Event, Host, OrderSync, Stored};
use ahw_core::plugin_tab::{Screen, read_screen, run_json};
use ahw_core::plugins::{PluginManager, Status as PluginStatus};
use chrono::{Local, NaiveDateTime, TimeZone};
use serde_json::{Value, json};
use tokio::sync::broadcast;

use crate::order_ai::teams_plugin;

const BEAT: Duration = Duration::from_secs(60);
/// The text of one order at a time, this far apart: Microsoft allows one read a second of a
/// channel, and forwarding of messages reads the same ones.
const TEXT_PACE: Duration = Duration::from_secs(3);
const IDLE: Duration = Duration::from_secs(1);
const CLEAN_EVERY: Duration = Duration::from_secs(3600);
/// The store of finished orders is asked for all of them at once.
const STORED_MAX: u64 = 100_000;

static SYNC: OnceLock<Arc<OrderSync>> = OnceLock::new();
/// The orders that have a window.
static OPEN: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());
static NOTICES: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn bus() -> &'static broadcast::Sender<Event> {
    static BUS: OnceLock<broadcast::Sender<Event>> = OnceLock::new();
    BUS.get_or_init(|| broadcast::channel(256).0)
}

pub fn subscribe() -> broadcast::Receiver<Event> {
    bus().subscribe()
}

/// `None` before the app started it, and in tests.
pub fn sync() -> Option<&'static Arc<OrderSync>> {
    SYNC.get()
}

pub fn set_open(order: &OrderRef, open: bool) {
    let mut all = lock(&OPEN);
    if open {
        all.insert(order.key());
    } else {
        all.remove(&order.key());
    }
}

/// The open windows of these orders read them again.
pub fn changed(source: &str, ids: &[String]) {
    let open: Vec<OrderRef> = (lock(&OPEN).iter())
        .filter_map(|key| OrderRef::from_key(key))
        .collect();
    for order in open {
        if order.source != source || !ids.contains(&order.id) {
            continue;
        }
        for part in Part::ALL {
            let order = order.clone();
            let _ = bus().send(Event::Changed { order, part });
        }
    }
}

/// The lines for the bell, taken once.
pub fn take_notices() -> Vec<String> {
    std::mem::take(&mut lock(&NOTICES))
}

pub fn now_ms() -> u64 {
    u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap_or(0)
}

/// "14:05"; with the day when it was not today.
pub fn clock(at: u64) -> String {
    let at = i64::try_from(at)
        .ok()
        .and_then(|ms| Local.timestamp_millis_opt(ms).single());
    at.map_or_else(String::new, |t| {
        let today = t.date_naive() == Local::now().date_naive();
        t.format(if today { "%H:%M" } else { "%H:%M %d/%m" })
            .to_string()
    })
}

type Busy = Arc<dyn Fn(&OrderRef) -> bool + Send + Sync>;

struct App {
    manager: Arc<PluginManager>,
    busy: Busy,
}

/// The enabled plugin of the knowledge store.
fn store(manager: &PluginManager) -> Option<SystemPlugin> {
    (manager.list().into_iter())
        .filter(|r| r.status == PluginStatus::Enabled)
        .find_map(|r| {
            let info = manager.info(&r.id)?;
            let tab = (info.tabs.iter())
                .find(|tab| ahw_core::plugin_kho::is_kho_command(&tab.command))?;
            let env = manager.process_env(&r.id).ok()?;
            Some(SystemPlugin::new(
                manager.plugin_dir(&r.id),
                tab.command.first()?.clone(),
                env,
            ))
        })
}

/// The answer of the store: `{"result": {"don": [{"id", "ma", "luc"}], "tong"}}`.
fn stored_of(answer: &Value) -> Result<Vec<Stored>, String> {
    let r = &answer["result"];
    let all = r["don"].as_array().ok_or("kho trả lời sai mẫu")?;
    // A part of the list would make a finished order look unfinished.
    if r["tong"].as_u64().is_some_and(|n| n > all.len() as u64) {
        return Err("kho không trả đủ danh sách đơn".into());
    }
    let id = |v: &Value| match v {
        Value::Number(n) => n.to_string(),
        v => v.as_str().unwrap_or_default().to_owned(),
    };
    Ok((all.iter())
        .map(|o| Stored {
            id: id(&o["id"]),
            code: o["ma"].as_str().unwrap_or_default().to_owned(),
            at: (o["luc"].as_str())
                .and_then(|t| NaiveDateTime::parse_from_str(t.get(..19)?, "%Y-%m-%dT%H:%M:%S").ok())
                .and_then(|t| Local.from_local_datetime(&t).earliest())
                .and_then(|t| u64::try_from(t.timestamp_millis()).ok()),
        })
        .collect())
}

impl Host for App {
    fn now(&self) -> u64 {
        now_ms()
    }

    fn plugin(&self) -> Option<(String, Arc<dyn PluginRun>)> {
        teams_plugin(&self.manager)
    }

    fn ai_busy(&self, order: &OrderRef) -> bool {
        (self.busy)(order)
    }

    fn is_open(&self, order: &OrderRef) -> bool {
        lock(&OPEN).contains(&order.key())
    }

    fn stored(&self) -> Result<Vec<Stored>, String> {
        let run = store(&self.manager).ok_or("chưa bật plugin kho tri thức")?;
        let mut args = ahw_core::plugin_kho_du::order_args("", false, 0);
        args["gioi_han"] = STORED_MAX.into();
        let ran = run
            .run(&["tool", ahw_core::plugin_kho_du::ORDERS], &args, BEAT)
            .map_err(|e| format!("không hỏi được kho: {e:?}"))?;
        if ran.code != Some(0) {
            return Err(format!("không hỏi được kho: {}", ran.stderr.trim()));
        }
        stored_of(&serde_json::from_str(&ran.stdout).map_err(|e| e.to_string())?)
    }

    fn trash(&self, path: &Path) -> io::Result<()> {
        SystemTrash.trash(path)
    }

    fn tell(&self, event: Event) {
        match event {
            Event::Notice(words) => lock(&NOTICES).push(words),
            // Nobody listens when no window is open.
            event => drop(bus().send(event)),
        }
    }
}

/// Starts the beat of this app; it ends with the app. `busy`: the AI works on the order now.
pub fn start(data_dir: &Path, manager: Arc<PluginManager>, busy: Busy) {
    let sync = Arc::new(OrderSync::new(data_dir, Arc::new(App { manager, busy })));
    if SYNC.set(Arc::clone(&sync)).is_err() {
        return;
    }
    let slow = Arc::clone(&sync);
    std::thread::spawn(move || {
        let mut due = Instant::now();
        loop {
            if Instant::now() >= due {
                due = Instant::now() + BEAT;
                if let Err(e) = sync.look() {
                    eprintln!("order beat: {e}");
                }
            }
            let began = Instant::now();
            let pace = if sync.text_step() { TEXT_PACE } else { IDLE };
            std::thread::sleep(pace.saturating_sub(began.elapsed()));
        }
    });
    std::thread::spawn(move || {
        let mut clean = Instant::now() + BEAT;
        loop {
            if Instant::now() >= clean {
                clean = Instant::now() + CLEAN_EVERY;
                slow.clean();
            }
            if !slow.media_step() {
                std::thread::sleep(IDLE);
            }
        }
    });
}

/// The files of the order that wait until the AI stops.
pub fn waiting(order: &OrderRef, account: &str) -> Vec<String> {
    let busy = sync().is_some_and(|s| s.ai_busy(order));
    if busy {
        order_copy::waiting(&order.folder(&crate::data_dir()), account)
    } else {
        Vec::new()
    }
}

// The lists of the Orders tab (A7).

/// Under this name: which list was the first of the last start.
const FIRST: (&str, &str) = ("_", "_dau");

/// Keeps what the Orders tab just got, when it is a view as it is saved.
pub fn keep_list(data_dir: &Path, plugin: &str, stdin: &Value, screen: &Screen, answer: &Value) {
    let Some((source, view)) = view_of(stdin, &screen.view.body) else {
        return;
    };
    let now = now_ms();
    let mut done = save_copy(&view_file(data_dir, plugin, &source, &view), answer, now);
    if stdin["truy_van"]["mo_tab"] == true {
        let first =
            json!({ "tai_khoan_id": account_of(answer), "nguon": source, "che_do_xem": view });
        done = done.and(save_copy(
            &view_file(data_dir, plugin, FIRST.0, FIRST.1),
            &first,
            now,
        ));
    }
    if let Err(e) = done {
        eprintln!("order list: {e}");
    }
}

/// The kept list of (source, view), or the one the tab opens with; and when it was read.
pub fn kept_list(
    data_dir: &Path,
    plugin: &str,
    plugin_dir: &Path,
    account: &str,
    which: Option<(String, String)>,
) -> Option<(Screen, u64)> {
    let (source, view) = match which {
        Some(w) => w,
        None => {
            let first = load_copy(&view_file(data_dir, plugin, FIRST.0, FIRST.1), account)?.data;
            (
                first["nguon"].as_str()?.to_owned(),
                first["che_do_xem"].as_str()?.to_owned(),
            )
        }
    };
    let copy = load_copy(&view_file(data_dir, plugin, &source, &view), account)?;
    // Two names can share a file.
    if copy.data["nguon"] != source || copy.data["che_do_xem"] != view {
        return None;
    }
    Some((read_screen(&copy.data, plugin_dir).ok()?, copy.at))
}

/// Who the plugin reads with now; empty when nobody is signed in, or the plugin is older.
pub fn account(
    manager: Option<&PluginManager>,
    plugin: &str,
    dir: &Path,
    tab: &[String],
) -> String {
    let env = manager
        .and_then(|m| m.process_env(plugin).ok())
        .unwrap_or_default();
    ahw_core::order_window::command(tab, "dang-dung")
        .and_then(|c| run_json(dir, &c, &json!({}), &env, Duration::from_secs(10)).ok())
        .map(|v| account_of(&v).to_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(source: &str, view: &str) -> Value {
        json!({"view": "bang_don", "tai_khoan_id": "a", "nguon": source, "che_do_xem": view,
            "ap_dung": {"nhom": [], "sap_xep": null, "loc": {}}, "nguon_ds": [], "ds_che_do_xem": [],
            "columns": ["Mã"], "cot": [], "cot_hien": ["LinkTitle"], "dong": [], "has_more": false})
    }

    fn keep(dir: &Path, stdin: &Value, v: &Value) {
        keep_list(dir, "teams", stdin, &read_screen(v, dir).unwrap(), v);
    }

    fn name(got: Option<(Screen, u64)>) -> Option<String> {
        match got?.0.view.body {
            ahw_core::plugin_tab::TabBody::Orders(o) => Some(format!("{}/{}", o.source, o.view)),
            _ => None,
        }
    }

    #[test]
    fn mn_01_each_view_ever_opened_is_there_again_and_the_tab_opens_with_the_last_first() {
        let d = tempfile::tempdir().unwrap();
        let get = |account: &str, which: Option<(&str, &str)>| {
            let which = which.map(|(s, v)| (s.to_owned(), v.to_owned()));
            name(kept_list(d.path(), "teams", d.path(), account, which))
        };
        assert_eq!(get("a", None), None);
        keep(
            d.path(),
            &json!({"truy_van": {"mo_tab": true}}),
            &answer("Đơn", "Gấp"),
        );
        keep(
            d.path(),
            &json!({"truy_van": {"che_do_xem": "ALL"}}),
            &answer("Đơn", "ALL"),
        );
        assert_eq!(get("a", None).as_deref(), Some("Đơn/Gấp"));
        assert_eq!(get("a", Some(("Đơn", "ALL"))).as_deref(), Some("Đơn/ALL"));
        assert_eq!(get("a", Some(("Đơn", "Khác"))), None);
        // Another account sees nothing of it.
        assert_eq!(get("b", None), None);
        assert_eq!(get("", Some(("Đơn", "ALL"))), None);
    }

    #[test]
    fn mn_02_a_search_is_not_kept() {
        let d = tempfile::tempdir().unwrap();
        let q = json!({"truy_van": {"che_do_xem": "ALL", "tim": {"chu": "x"}}});
        keep(d.path(), &q, &answer("Đơn", "ALL"));
        let which = Some(("Đơn".to_owned(), "ALL".to_owned()));
        assert!(kept_list(d.path(), "teams", d.path(), "a", which).is_none());
    }

    #[test]
    fn mn_03_the_store_answers_with_all_orders_or_not_at_all() {
        let all = json!({"result": {"tong": 2, "don": [
            {"id": 3832, "ma": "A-1", "luc": "2026-12-24T12:36:04"}, {"id": "7", "ma": "A-2"}]}});
        let got = stored_of(&all).unwrap();
        assert_eq!((got[0].id.as_str(), got[0].code.as_str()), ("3832", "A-1"));
        assert!(got[0].at.is_some() && got[1].at.is_none() && got[1].id == "7");
        let mut part = all.clone();
        part["result"]["tong"] = 3.into();
        assert!(stored_of(&part).is_err());
        assert!(stored_of(&json!({"error": "x"})).is_err());
    }

    #[test]
    fn mn_04_the_time_of_a_copy_has_its_day_when_it_is_not_from_today() {
        assert_eq!(clock(now_ms()).len(), 5);
        assert_eq!(clock(now_ms() - 3 * 86_400_000).len(), 11);
    }
}

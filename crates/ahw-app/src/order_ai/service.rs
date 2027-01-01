//! Wires the intake to the running app: the background thread, what the window shows of it,
//! and the status table of the coordinator chat.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ahw_core::assistant::pool::ChatState;
use ahw_core::context::Context;
use ahw_core::donai::board::State;
use ahw_core::donai::inbox::{self, Delivery, Inbox};
use ahw_core::donai::order::OrderRef;
use ahw_core::donai::status::{self, Waiting};
use ahw_core::donai::teams::Teams;
use ahw_core::donai::watchdog::Found;
use ahw_core::order_sync::is_done;
use ahw_core::plugins::PluginManager;
use ahw_core::quy_trinh::dieu_kien::Fire;
use dioxus::prelude::*;

use super::hub::{Alarm, OrderAi, Session};
use super::intake::Service;
use super::now::{Looked, Now};
use super::table::{StatusTable, TableRow, table_rows};
use super::teams_plugin;
use crate::assistant::{self, Assistant};
use crate::bell::AssistantWaiting;
use crate::phone::api::Notice;
use crate::quy_trinh::chay::{self, Phase, Rules, Spot, Task, Track, add_matches};
use crate::strings::t;

/// How often the thread looks; the kept chats of orders less often.
const TICK: Duration = Duration::from_secs(1);
const WARM_EVERY: u32 = 5;

/// A waiting line of the bell that is of an order, before the order's key.
pub const BELL_ORDER: &str = "order:";

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[derive(Clone)]
pub struct Intake {
    data_dir: PathBuf,
    hub: Arc<OrderAi>,
    service: Arc<Service>,
    assistant: Arc<Assistant>,
    now: Arc<Now>,
    manager: Arc<PluginManager>,
    /// The rules of the processes (G20).
    pub rules: Arc<Rules>,
}

/// Starts the intake of this app; it ends with the app.
pub fn start(
    data_dir: &Path,
    ctx: Context,
    assistant: Arc<Assistant>,
    manager: Arc<PluginManager>,
) -> Result<Intake, String> {
    let hub = OrderAi::shared(data_dir, ctx)?;
    hub.set_assistant(Arc::clone(&assistant));
    let now_plugin = Arc::clone(&manager);
    assistant.set_coordinator_plugin(Arc::new(move || teams_plugin(&now_plugin)));
    // The pinned chat is there from the first start.
    assistant.coordinator()?;
    super::watch::start(
        data_dir,
        assistant.context(),
        Arc::clone(&hub),
        Arc::clone(&manager),
    );
    let service = Arc::new(Service::new(data_dir, Arc::clone(&hub)));
    let rules = Arc::new(Rules::new(data_dir, &crate::quy_trinh::skills_dir()));
    let chats = Arc::clone(&assistant);
    let open = move |d: &Delivery| {
        // Another model does not know the skills.
        if !chats.claude_selected() {
            return Err(t("qt.need_claude").to_owned());
        }
        if chats.active().len() >= assistant::MAX_RUNNING {
            return Err(String::new());
        }
        let id = chats.new_chat()?;
        chats.rename(&id, &d.code)?;
        chats.post(&id, &d.text, &[], "").map(|_| ())
    };
    service.set_processes(Arc::clone(&rules), Box::new(open));
    let rules_plugin = Arc::clone(&manager);
    chay::start(Arc::clone(&rules), move || teams_plugin(&rules_plugin));
    let kept = Arc::clone(&assistant);
    let looked = Arc::clone(&service);
    let kept_plugins = Arc::clone(&manager);
    std::thread::spawn(move || {
        let mut beat = 0u32;
        loop {
            let mut post = |text: &str| {
                let id = assistant.coordinator()?;
                // Only when its turn can start now: a message in the queue of the panel is
                // lost when the app closes. An empty error says "later".
                let active = assistant.active();
                if active.len() >= assistant::MAX_RUNNING || active.iter().any(|(c, _)| *c == id) {
                    return Err(String::new());
                }
                assistant.post(&id, text, &[], "").map(|_| ())
            };
            looked.tick(now_ms(), teams_plugin(&manager), &mut post);
            if beat.is_multiple_of(WARM_EVERY) {
                let orders = looked.warm_orders();
                if !orders.is_empty() {
                    assistant.start_warmer();
                }
                assistant.sync_order_warm(&orders);
            }
            beat = beat.wrapping_add(1);
            std::thread::sleep(TICK);
        }
    });
    Ok(Intake {
        data_dir: data_dir.to_owned(),
        hub,
        service,
        assistant: kept,
        now: Arc::new(Now::new(data_dir)),
        manager: kept_plugins,
        rules,
    })
}

impl Intake {
    /// Whether the AI works on `order`, or waits for an answer in the middle of it.
    pub fn works_on(&self, order: &OrderRef) -> bool {
        matches!(
            self.hub.board_state(&order.key()),
            Some(State::Running | State::Waiting)
        )
    }

    /// The sessions of a skill that run or wait now, and how far each is. `lists` are the
    /// statuses of the orders by their keys, `None` when Lists could not be read.
    pub fn tasks(
        &self,
        fires: &[Fire],
        lists: Option<&BTreeMap<String, Vec<String>>>,
    ) -> Vec<Task> {
        let status = |key: &str| lists.and_then(|l| l.get(key));
        let looked = Looked {
            running: self.hub.running(),
            line: self.hub.line(),
            over: &|key| status(key).is_some_and(|s| is_done(s)) && self.hub.settle(key),
        };
        let mut all = self.now.orders(looked, now_ms());
        for task in &mut all {
            if let Spot::Order(key) = &task.spot {
                task.status = status(key).cloned();
            }
        }
        let active = self.assistant.active();
        if !active.is_empty() {
            let names = self.assistant.chats();
            for (id, state) in active {
                let Some(track) = Track::of(&self.assistant.lines(&id)) else {
                    continue;
                };
                let name = (names.iter().find(|c| c.id == id)).map(|c| c.name.clone());
                let phase = if state == ChatState::WaitingConfirm {
                    Phase::Asks("qt.wait_answer")
                } else {
                    Phase::Runs
                };
                let name = name.unwrap_or_default();
                all.push(Task::new(name, track, Spot::Chat(id), phase));
            }
        }
        if !fires.is_empty() {
            let begun = self.now.begun(&all, now_ms());
            let watched = lists.map(|l| l.keys().cloned().collect());
            add_matches(&mut all, fires, begun, watched.as_ref());
        }
        all
    }

    pub fn hub(&self) -> &OrderAi {
        &self.hub
    }

    pub fn assistant(&self) -> &Arc<Assistant> {
        &self.assistant
    }

    pub fn manager(&self) -> &PluginManager {
        &self.manager
    }

    /// The orders that wait for the user, for the notification bar of a phone: no word of what is
    /// asked, which [`Self::waiting`] has.
    pub fn phone_notices(&self) -> Vec<Notice> {
        let mut out: Vec<Notice> = (self.hub.waiting().into_iter())
            .map(|(order, _, what)| {
                let words = t("phone.tell_question").replace("{code}", &self.code(&order));
                let key = order.key();
                // The next question of the same order is news again.
                let mut h = DefaultHasher::new();
                what.hash(&mut h);
                Notice::new(
                    &format!("{key}/{:x}", h.finish()),
                    "duyet",
                    words,
                    format!("don:{key}"),
                )
            })
            .collect();
        for row in status::rows(&self.data_dir, now_ms()).unwrap_or_default() {
            if row.waiting == Waiting::Approval {
                let words = t("donai.wait_send").replace("{code}", &row.code);
                let key = &row.key;
                out.push(Notice::new(
                    &format!("{key}/gui"),
                    "duyet",
                    words,
                    format!("don:{key}"),
                ));
            }
        }
        out
    }

    /// The code people call an order by.
    pub fn code(&self, order: &OrderRef) -> String {
        (Inbox::new(&self.data_dir).book().get(&order.key()))
            .map(|k| k.code.clone())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| order.id.clone())
    }

    /// The session of an order, for a phone (G33).
    pub fn session(&self, order: OrderRef) -> Result<Arc<Session>, String> {
        let (_, run) = (teams_plugin(&self.manager).filter(|(id, _)| *id == order.plugin))
            .ok_or_else(|| t("assistant.no_orders").to_owned())?;
        let code = self.code(&order);
        Ok(self.hub.session(order, &code, run))
    }

    /// The orders a card, a send or the watchdog may ask the user about: (key, code), each once.
    pub fn to_look_at(&self, tasks: &[Task]) -> Vec<(String, String)> {
        let mut out: BTreeMap<String, String> = BTreeMap::new();
        for w in self.waiting() {
            if let Some(o) = w.chat.strip_prefix(BELL_ORDER).and_then(OrderRef::from_key) {
                out.insert(o.key(), self.code(&o));
            }
        }
        for task in tasks {
            if let Spot::Order(key) = &task.spot
                && !self.hub.watched(key).is_empty()
            {
                out.insert(key.clone(), task.live.name.clone());
            }
        }
        out.into_iter().collect()
    }

    /// Opens the session of the order with this code, as the assistant's own tool does.
    pub fn start_order(&self, code: &str) -> Result<(), String> {
        ahw_core::assistant::app::orders::start(&self.assistant.tools(), code)
    }

    /// Takes an order off the list; nothing is written to Teams.
    pub fn drop_order(&self, key: &str) -> Result<(), String> {
        self.hub.drop_order(key)
    }

    fn teams(&self, key: &str) -> Result<Teams, String> {
        let order = OrderRef::from_key(key).ok_or("mã đơn không đọc được")?;
        let (_, run) = (teams_plugin(&self.manager).filter(|(id, _)| *id == order.plugin))
            .ok_or_else(|| t("assistant.no_orders").to_owned())?;
        Ok(Teams::new(run, order))
    }

    /// The statuses of an order on Lists, read now.
    pub fn statuses(&self, key: &str) -> Result<Vec<String>, String> {
        self.teams(key)?.statuses()
    }

    /// Marks an order complete on Lists; `shown` is the status the user agreed to replace.
    pub fn complete(&self, key: &str, shown: &[String]) -> Result<(), String> {
        self.teams(key)?.complete(shown)?;
        if let Some(o) = OrderRef::from_key(key) {
            crate::order_beat::changed(&o.source, std::slice::from_ref(&o.id));
            crate::order_window::changed(o.plugin, o.source, o.id);
        }
        Ok(())
    }

    /// The lines for the bell, taken once.
    pub fn take_notices(&self) -> Vec<inbox::Notice> {
        let inbox = Inbox::new(&self.data_dir);
        let mut notices = inbox.notices();
        let ids: Vec<String> = notices.iter().map(|n| n.id.clone()).collect();
        if !ids.is_empty() && inbox.clear_notices(&ids).is_err() {
            notices.clear();
        }
        notices
    }

    /// What the watchdog found since the last call.
    pub fn take_alarms(&self) -> Vec<Alarm> {
        self.hub.take_alarms()
    }

    /// "Dừng phiên" at the bell: only the turn the line is about.
    pub fn stop_turn(&self, key: &str, turn: usize) -> Result<(), String> {
        self.hub.stop_turn(key, turn)
    }

    /// Why the last read failed, if it did.
    pub fn problem(&self) -> Option<inbox::Notice> {
        self.service.problem()
    }

    /// The orders that wait for the PO: a card of a session, or a send to approve.
    pub fn waiting(&self) -> Vec<AssistantWaiting> {
        let book = Inbox::new(&self.data_dir).book();
        let code = |order: &OrderRef| {
            book.get(&order.key())
                .map(|k| k.code.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| order.id.clone())
        };
        let mut out: Vec<AssistantWaiting> = (self.hub.waiting().into_iter())
            .map(|(order, _, what)| AssistantWaiting {
                chat: format!("{BELL_ORDER}{}", order.key()),
                what: t("donai.wait_question")
                    .replace("{code}", &code(&order))
                    .replace("{what}", &what),
            })
            .collect();
        for row in status::rows(&self.data_dir, now_ms()).unwrap_or_default() {
            let chat = format!("{BELL_ORDER}{}", row.key);
            if row.waiting == Waiting::Approval && !out.iter().any(|w| w.chat == chat) {
                out.push(AssistantWaiting {
                    chat,
                    what: t("donai.wait_send").replace("{code}", &row.code),
                });
            }
        }
        out
    }
}

/// Opens the AI tab of an order, by its key.
#[derive(Clone, Copy)]
pub struct OpenOrder(pub Callback<String>);

/// `row` with what the watchdog found in the turn that runs.
pub fn with_watch(mut row: TableRow, found: &[Found]) -> TableRow {
    for f in found {
        row.wait = true;
        row.state = format!("{}. {}: {}", row.state, t("watch.title"), f.words);
    }
    row
}

/// The table with the heat of each chat.
fn rows_now(data_dir: &Path, hub: &OrderAi, assistant: &Assistant) -> Vec<TableRow> {
    let cards: BTreeSet<String> = (hub.waiting().into_iter())
        .map(|(order, ..)| order.key())
        .collect();
    let now = now_ms();
    let rows = table_rows(data_dir, now, &cards).unwrap_or_default();
    let mut rows: Vec<TableRow> = (rows.into_iter())
        .map(|row| {
            let found = hub.watched(&row.key);
            with_watch(row, &found)
        })
        .collect();
    for row in &mut rows {
        let Some(order) = OrderRef::from_key(&row.key) else {
            continue;
        };
        row.heat = (assistant.heat_at(&assistant::order_chat_key(&order), now))
            .and_then(assistant::mark_words);
    }
    rows
}

/// The status table above the coordinator chat.
#[component]
pub fn CoordinatorTable() -> Element {
    let ctx = try_use_context::<assistant::AssistantCtx>();
    let open = try_use_context::<OpenOrder>();
    let mut rows = use_signal(Vec::<TableRow>::new);
    use_future(move || {
        let ctx = ctx.clone();
        async move {
            let Some(ctx) = ctx else { return };
            let a = ctx.assistant;
            let Ok(hub) = OrderAi::shared(a.data_dir(), a.context()) else {
                return;
            };
            loop {
                let (a, hub) = (Arc::clone(&a), Arc::clone(&hub));
                let got =
                    tokio::task::spawn_blocking(move || rows_now(a.data_dir(), &hub, &a)).await;
                if let Ok(now) = got
                    && *rows.peek() != now
                {
                    rows.set(now);
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    });
    rsx! {
        StatusTable {
            rows: rows(),
            on_open: move |(key, _): (String, String)| {
                if let Some(open) = open {
                    open.0.call(key);
                }
            },
        }
    }
}

//! The order sessions of the app (G19 batch 3): one for every order, kept while the app runs.
//! This is the only place that runs a chat of an order, and it always makes the agent with
//! `Agent::with_order`. The sessions share one board (at most five run at once).

use std::collections::{BTreeMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::agent::Agent;
use ahw_core::assistant::ask::{self, ASK_USER};
use ahw_core::assistant::confirm::{Decision, ORDER_WORK_WAIT};
use ahw_core::assistant::hub::FlowHub;
use ahw_core::assistant::pool::{ChatPool, ChatState, MakeAgent};
use ahw_core::assistant::session::{Line, SessionEvent as E, Sessions};
use ahw_core::assistant::tools::{Host as ToolHost, Tools};
use ahw_core::claude::{self, Engine, Mode};
use ahw_core::command::Editor;
use ahw_core::cong_ty::{self, Companies};
use ahw_core::context::Context;
use ahw_core::donai::board::{Board, MAX_RUNNING, Slot, State};
use ahw_core::donai::inbox::{Attached, Delivery, Inbox, Job, Notice, NoticeKind, Origin};
use ahw_core::donai::order::{OrderRef, chat_of, ensure_chat};
use ahw_core::donai::outbox::{Outbox, Outcome, Record, Status as Sent};
use ahw_core::donai::settings::Settings;
use ahw_core::donai::teams::{PluginRun, Teams};
use ahw_core::donai::tools::{Desk, ask_owner, order_session, outbox_dir, picture_folders};
use ahw_core::donai::watchdog::{self, Found};
use ahw_core::files::base64;
use ahw_core::host::Host as Engines;
use ahw_core::types::PortTypes;

use super::{CompanyView, PaneAct, PaneView, SendCard, Status};
use crate::assistant::{self, Assistant, ClaudeLook, ClaudeOpen, ClaudeStatus};
use crate::strings::t;

/// The skill that does an order.
pub const SKILL: &str = "ohta-lamdon";
/// A question of an order waits this long: the PO may be away for days.
const CARD_WAIT: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// How often the sessions are looked after.
const TICK: Duration = Duration::from_millis(500);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// An order session has no tool of the assistant, so its tool table reaches nothing.
struct NoHost;

impl ToolHost for NoHost {
    fn engine(&self, _: &str) -> Result<Arc<Engines>, String> {
        Err(t("order.ai.no_tools").to_owned())
    }
    fn open_workflow(&self, _: &str) -> Result<(), String> {
        Err(t("order.ai.no_tools").to_owned())
    }
    fn editor(&self, _: &str) -> Result<Arc<Mutex<Editor>>, String> {
        Err(t("order.ai.no_tools").to_owned())
    }
}

/// Looks for a Python outside the given folders.
type FindPython = Arc<dyn Fn(&[PathBuf]) -> Option<PathBuf> + Send + Sync>;

/// What the hub and the makers of its agents share.
struct Shared {
    data_dir: PathBuf,
    ctx: Context,
    look: Mutex<ClaudeLook>,
    open: Mutex<ClaudeOpen>,
    /// Set by a test; else the folders of Claude Code are looked at.
    skill: Mutex<Option<bool>>,
    board: Arc<Board>,
    python: Mutex<FindPython>,
    /// How long a permission card of a session waits.
    work_wait: Mutex<Duration>,
    /// Keeps the chats warm and tells their heat.
    warm: Mutex<Option<Arc<Assistant>>>,
}

/// One message that waits for its turn.
#[derive(Debug, Clone)]
struct Msg {
    text: String,
    files: Vec<Attached>,
    /// The work of the inbox it is; `None` when typed in the app.
    delivery: Option<Delivery>,
}

/// The turn a session runs now.
#[derive(Clone)]
struct Turn {
    msg: Msg,
    /// Lines of the chat before it.
    lines: usize,
}

const AGAIN: &str = "(Tin này được giao lại vì app đã đóng giữa chừng. Xem lại cuộc chat, \
                     không làm lại việc đã xong.)";
const AFTER_LIMIT: &str = "(Đã hết thời gian chờ hạn mức. Làm tiếp từ chỗ dừng.)";

/// `text` with `note` after it: a command must stay at the start.
fn with_note(text: &str, note: &str) -> String {
    if text.contains(note) {
        text.to_owned()
    } else {
        format!("{text}\n\n{note}")
    }
}

/// What the session is told when `d` is given to it.
pub fn words_of(d: &Delivery) -> String {
    let mut text = d.text.clone();
    if d.started {
        text = with_note(&text, AGAIN);
    }
    if d.not_before_ms > 0 {
        text = with_note(&text, AFTER_LIMIT);
    }
    text
}

/// The same work once more: it goes on where it stopped.
pub fn goes_on(text: &str) -> bool {
    text.contains(AGAIN) || text.contains(AFTER_LIMIT)
}

impl Shared {
    /// The Python of the order sessions, never one of a folder they can write. The first
    /// search takes a while: not for the interface thread.
    fn find_python(&self) -> Option<PathBuf> {
        let mut forbidden = vec![self.data_dir.clone()];
        let folders = Settings::load(&self.data_dir).folders.into_iter();
        forbidden.extend(folders.filter(|f| f.write).map(|f| f.path));
        let find = Arc::clone(&lock(&self.python));
        find(&forbidden)
    }

    fn claude(&self) -> Result<PathBuf, String> {
        let look = Arc::clone(&lock(&self.look));
        match look() {
            ClaudeStatus::Ready { program, .. } => Ok(program),
            ClaudeStatus::Old { version } => {
                Err(t("assistant.cc_old").replace("{version}", &version))
            }
            ClaudeStatus::Missing => Err(t("order.ai.no_claude").to_owned()),
        }
    }

    fn has_skill(&self) -> bool {
        if let Some(said) = *lock(&self.skill) {
            return said;
        }
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
        let on_disk = home.is_some_and(|h| {
            Path::new(&h)
                .join(".claude")
                .join("skills")
                .join(SKILL)
                .join("SKILL.md")
                .is_file()
        });
        // A skill of a plugin is named `plugin:skill`; only a session tells those.
        on_disk
            || (claude::commands(&self.data_dir).iter())
                .any(|n| n.rsplit(':').next() == Some(SKILL))
    }
}

/// One order and its one chat.
pub struct Session {
    order: OrderRef,
    code: Mutex<String>,
    /// The plugin as it is installed now; replaced when the order is opened again.
    plugin: Arc<Mutex<Arc<dyn PluginRun>>>,
    pool: ChatPool,
    /// Messages that wait for their turn.
    queue: Mutex<VecDeque<Msg>>,
    turn: Mutex<Option<Turn>>,
    /// Waits for the usage limit to open again.
    limited: AtomicBool,
    /// The first of `queue` could not start; the next message of the PO tries again.
    stuck: AtomicBool,
    fetched: AtomicBool,
    /// Claude Code and the skill were looked for once.
    looked: AtomicBool,
    notice: Mutex<Option<String>>,
    pictures: Mutex<BTreeMap<String, Arc<str>>>,
    /// By the path of the file; `None`: not a picture.
    sent_pictures: Mutex<BTreeMap<PathBuf, Option<Arc<str>>>>,
}

impl Session {
    /// The pictures among the files of a send, each read once: a card's copies never change.
    fn send_pictures(&self, files: &[PathBuf]) -> Vec<(String, Arc<str>)> {
        let mut kept = lock(&self.sent_pictures);
        (files.iter())
            .filter_map(|f| {
                let url = (kept.entry(f.clone())).or_insert_with(|| picture_url(f));
                let name = f.file_name()?.to_string_lossy().into_owned();
                Some((name, url.clone()?))
            })
            .collect()
    }

    pub fn order(&self) -> &OrderRef {
        &self.order
    }

    fn teams(&self) -> Teams {
        Teams::new(Arc::clone(&lock(&self.plugin)), self.order.clone())
    }
}

/// What the watchdog found, for the bell (G32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alarm {
    /// The key of the order, and the turn it is about.
    pub key: String,
    pub turn: usize,
    pub code: String,
    pub found: Found,
}

pub struct OrderAi {
    shared: Arc<Shared>,
    sessions: Mutex<BTreeMap<String, Arc<Session>>>,
    /// By order: the last turn the watchdog found something in, and what.
    watched: Mutex<BTreeMap<String, (usize, Vec<Found>)>>,
    /// Those the bell did not take yet.
    alarms: Mutex<Vec<Alarm>>,
    /// One pump at a time, so two never start the same message.
    pumping: Mutex<()>,
}

impl OrderAi {
    pub fn new(data_dir: &Path, ctx: Context) -> Result<Arc<Self>, String> {
        let board = Board::open(&outbox_dir(data_dir).join("board.json"))?;
        // Orders that waited in line when the app closed have no message any more.
        while let Some(order) = board.next() {
            board.set(&order, State::Stopped)?;
        }
        Ok(Arc::new(Self {
            shared: Arc::new(Shared {
                data_dir: data_dir.to_owned(),
                ctx,
                look: Mutex::new(Arc::new(assistant::find_claude)),
                open: Mutex::new(Arc::new(|p| {
                    Arc::new(claude::SystemCli::new(p)) as Arc<dyn claude::Cli>
                })),
                skill: Mutex::default(),
                board: Arc::new(board),
                python: Mutex::new(Arc::new(claude::python::cached)),
                work_wait: Mutex::new(ORDER_WORK_WAIT),
                warm: Mutex::default(),
            }),
            sessions: Mutex::default(),
            watched: Mutex::default(),
            alarms: Mutex::default(),
            pumping: Mutex::default(),
        }))
    }

    /// The hub of the app: one for a data folder, with a thread that looks after it.
    pub fn shared(data_dir: &Path, ctx: Context) -> Result<Arc<Self>, String> {
        static HUBS: Mutex<Vec<(PathBuf, Arc<OrderAi>)>> = Mutex::new(Vec::new());
        let mut hubs = lock(&HUBS);
        if let Some((_, hub)) = hubs.iter().find(|h| h.0 == data_dir) {
            return Ok(Arc::clone(hub));
        }
        let hub = Self::new(data_dir, ctx)?;
        hubs.push((data_dir.to_owned(), Arc::clone(&hub)));
        let pumped = Arc::clone(&hub);
        std::thread::spawn(move || {
            loop {
                pumped.pump();
                std::thread::sleep(TICK);
            }
        });
        Ok(hub)
    }

    /// Another finder, process maker and answer about the skill, so a test starts nothing.
    #[cfg(test)]
    pub fn fake(&self, look: ClaudeLook, open: ClaudeOpen, skill: bool) {
        *lock(&self.shared.look) = look;
        *lock(&self.shared.open) = open;
        *lock(&self.shared.skill) = Some(skill);
        self.set_python(Arc::new(|_| None));
    }

    #[cfg(test)]
    pub fn set_state(&self, key: &str, state: State) {
        self.shared.board.set(key, state).unwrap();
    }

    #[cfg(test)]
    pub fn set_python(&self, find: FindPython) {
        *lock(&self.shared.python) = find;
    }

    #[cfg(test)]
    pub fn set_work_wait(&self, wait: Duration) {
        *lock(&self.shared.work_wait) = wait;
    }

    pub fn session(&self, order: OrderRef, code: &str, plugin: Arc<dyn PluginRun>) -> Arc<Session> {
        let mut all = lock(&self.sessions);
        let key = order.key();
        if let Some(s) = all.get(&key) {
            *lock(&s.code) = code.to_owned();
            *lock(&s.plugin) = plugin;
            return Arc::clone(s);
        }
        let plugin = Arc::new(Mutex::new(plugin));
        let root = order.chat_root(&self.shared.data_dir);
        let flows = FlowHub::new(self.shared.ctx.clone(), PortTypes::default());
        let redactor = assistant::redactor_of(&self.shared.ctx);
        let sessions = Sessions::new(&root).with_redactor(Arc::clone(&redactor));
        let make = maker(Arc::clone(&self.shared), order.clone(), Arc::clone(&plugin));
        let pool = ChatPool::new(sessions, flows, make)
            .with_redactor(redactor)
            .with_confirm_timeout(CARD_WAIT);
        // A turn the app was closed in gets its line.
        let _ = pool.recover();
        let s = Arc::new(Session {
            order,
            code: Mutex::new(code.to_owned()),
            plugin,
            pool,
            queue: Mutex::default(),
            turn: Mutex::default(),
            limited: AtomicBool::new(false),
            stuck: AtomicBool::new(false),
            fetched: AtomicBool::new(false),
            looked: AtomicBool::new(false),
            notice: Mutex::default(),
            pictures: Mutex::default(),
            sent_pictures: Mutex::default(),
        });
        all.insert(key, Arc::clone(&s));
        // Looked for as the session opens, so that its first turn need not wait.
        let shared = Arc::clone(&self.shared);
        std::thread::spawn(move || shared.find_python());
        s
    }

    /// Whether a session can run at all: Claude Code and the skill are there.
    pub fn ready(&self) -> Result<(), String> {
        self.shared.claude()?;
        if self.shared.has_skill() {
            Ok(())
        } else {
            Err(t("order.ai.no_skill").to_owned())
        }
    }

    /// "Làm đơn".
    pub fn start(&self, s: &Session) -> Result<(), String> {
        if let Err(why) = self.ready() {
            *lock(&s.notice) = Some(why.clone());
            return Err(why);
        }
        let code = lock(&s.code).clone();
        self.enqueue(s, format!("/{SKILL} {code}"))
    }

    pub fn set_assistant(&self, assistant: Arc<Assistant>) {
        *lock(&self.shared.warm) = Some(assistant);
    }

    fn assistant(&self) -> Option<Arc<Assistant>> {
        lock(&self.shared.warm).clone()
    }

    pub fn board_state(&self, key: &str) -> Option<State> {
        self.shared.board.state(key)
    }

    /// Whether the session of `key` already has this work of the inbox.
    pub fn holds(&self, key: &str, delivery: &str) -> bool {
        let Some(s) = lock(&self.sessions).get(key).cloned() else {
            return false;
        };
        let is = |m: &Msg| m.delivery.as_ref().is_some_and(|d| d.id == delivery);
        let queued = lock(&s.queue).iter().any(is);
        queued || lock(&s.turn).as_ref().is_some_and(|t| is(&t.msg))
    }

    /// Puts work of the inbox in line in the session of its order, once.
    pub fn deliver(&self, s: &Session, delivery: Delivery) {
        // No turn ends while this looks: what was done meanwhile is not put back.
        let _pumping = lock(&self.pumping);
        let waits = (self.inbox().pending().iter()).any(|p| p.id == delivery.id);
        if !waits || self.holds(&s.order.key(), &delivery.id) {
            return;
        }
        let text = words_of(&delivery);
        s.limited.store(false, Ordering::SeqCst);
        lock(&s.queue).push_back(Msg {
            text,
            files: delivery.files.clone(),
            delivery: Some(delivery),
        });
        s.stuck.store(false, Ordering::SeqCst);
    }

    /// `/dung`: the running turn stops and what waits is dropped.
    pub fn stop_order(&self, key: &str) -> Result<(), String> {
        let s = lock(&self.sessions).get(key).cloned();
        let inbox = self.inbox();
        if let Some(s) = s {
            let dropped: Vec<Msg> = lock(&s.queue).drain(..).collect();
            for d in dropped.iter().filter_map(|m| m.delivery.as_ref()) {
                inbox.done(&d.id)?;
            }
            s.limited.store(false, Ordering::SeqCst);
            if let Some(chat) = chat_of(&self.shared.data_dir, &s.order) {
                s.pool.stop(&chat);
            }
        }
        self.shared.board.set(key, State::Stopped)
    }

    /// Stops an order and drops its work that no session took yet, so nothing of it waits its turn.
    pub fn clear_order(&self, key: &str) -> Result<(), String> {
        for d in self.work_of(key) {
            self.inbox().done(&d.id)?;
        }
        self.stop_order(key)
    }

    /// The work of an order that is not done yet.
    pub fn work_of(&self, key: &str) -> Vec<Delivery> {
        let mut all = self.inbox().pending();
        all.retain(|d| {
            let of_it = d.order.as_ref().is_some_and(|o| o.key() == key);
            of_it && matches!(d.job, Job::Start | Job::Message)
        });
        all
    }

    /// The user takes an order off the list (G24 items 7 to 11): also its sends that wait for a
    /// yes or a look. It is listed again once it has new work.
    pub fn drop_order(&self, key: &str) -> Result<(), String> {
        let outbox = Outbox::open(&outbox_dir(&self.shared.data_dir))?;
        for r in outbox.records() {
            if r.order == key && matches!(r.status, Sent::Waiting | Sent::Unknown) {
                outbox.reject(&r.id)?;
            }
        }
        self.clear_order(key)
    }

    /// An order that is over on Lists leaves the list; `false` when its session has work.
    pub fn settle(&self, key: &str) -> bool {
        self.shared.board.stop_at_rest(key).unwrap_or_default()
    }

    /// The orders whose session runs a turn now: its key, code and whether a card waits.
    pub fn running(&self) -> Vec<(String, String, bool)> {
        let all: Vec<Arc<Session>> = lock(&self.sessions).values().cloned().collect();
        (all.iter())
            .filter_map(|s| {
                let asks = self.state_of(s)? == ChatState::WaitingConfirm;
                Some((s.order.key(), lock(&s.code).clone(), asks))
            })
            .collect()
    }

    /// The turns that run now, for the watchdog.
    pub fn turns(&self) -> Vec<watchdog::Turn> {
        let all: Vec<Arc<Session>> = lock(&self.sessions).values().cloned().collect();
        (all.iter())
            .filter_map(|s| {
                let from = lock(&s.turn).as_ref()?.lines;
                Some(watchdog::Turn {
                    key: s.order.key(),
                    code: lock(&s.code).clone(),
                    from,
                    works: self.state_of(s)? == ChatState::Running,
                })
            })
            .collect()
    }

    fn turn_of(&self, key: &str) -> Option<usize> {
        let of = |t: &watchdog::Turn| t.key == key;
        self.turns().into_iter().find(of).map(|t| t.from)
    }

    /// What the watchdog found in the turn of `key` that runs now.
    pub fn watched(&self, key: &str) -> Vec<Found> {
        let now = self.turn_of(key);
        (lock(&self.watched).get(key))
            .filter(|(turn, _)| Some(*turn) == now)
            .map_or_else(Vec::new, |(_, found)| found.clone())
    }

    /// Keeps what was found in `turn` and tells the bell; nothing once the turn is over.
    pub fn found(&self, turn: &watchdog::Turn, found: Vec<Found>) {
        if found.is_empty() || self.turn_of(&turn.key) != Some(turn.from) {
            return;
        }
        let mut watched = lock(&self.watched);
        let kept = watched.entry(turn.key.clone()).or_default();
        if kept.0 != turn.from {
            *kept = (turn.from, Vec::new());
        }
        for f in found {
            kept.1.push(f.clone());
            lock(&self.alarms).push(Alarm {
                key: turn.key.clone(),
                turn: turn.from,
                code: turn.code.clone(),
                found: f,
            });
        }
    }

    pub fn take_alarms(&self) -> Vec<Alarm> {
        std::mem::take(&mut lock(&self.alarms))
    }

    /// The PO stops the turn an alarm was about; a later one is left alone.
    pub fn stop_turn(&self, key: &str, turn: usize) -> Result<(), String> {
        if self.turn_of(key) != Some(turn) {
            return Err(t("watch.over").to_owned());
        }
        self.clear_order(key)
    }

    /// The orders in line, first first, and the message each waits with when it is known.
    pub fn line(&self) -> Vec<(String, Option<String>)> {
        let sessions = lock(&self.sessions).clone();
        (self.shared.board.line().into_iter())
            .map(|key| {
                let first = |s: &Arc<Session>| lock(&s.queue).front().map(|m| m.text.clone());
                let text = sessions.get(&key).and_then(first);
                (key, text)
            })
            .collect()
    }

    /// The cards that wait for the PO: order, code and what is asked.
    pub fn waiting(&self) -> Vec<(OrderRef, String, String)> {
        let all: Vec<Arc<Session>> = lock(&self.sessions).values().cloned().collect();
        let mut out = Vec::new();
        for s in all {
            if let Some(c) = s.pool.pending_cards().into_iter().next() {
                out.push((s.order.clone(), lock(&s.code).clone(), c.card.summary));
            }
        }
        out
    }

    /// A line at the bell about the order of `s`.
    fn tell(&self, s: &Session, id: String, words: &'static str, why: &str) -> Result<(), String> {
        let code = lock(&s.code).clone();
        self.inbox().notify(Notice {
            id,
            kind: NoticeKind::Problem,
            who: t(words).replace("{code}", &code).replace("{why}", why),
            code,
            add: None,
        })
    }

    fn inbox(&self) -> Inbox {
        Inbox::new(&self.shared.data_dir)
    }

    /// The lines of the chat of the order now.
    fn events(&self, s: &Session) -> Vec<E> {
        let root = s.order.chat_root(&self.shared.data_dir);
        chat_of(&self.shared.data_dir, &s.order)
            .and_then(|id| Sessions::new(&root).open(&id).ok())
            .and_then(|log| log.events().ok())
            .unwrap_or_default()
            .into_iter()
            .map(|l| l.event)
            .collect()
    }

    /// A turn ended: its work leaves the inbox, or waits for the usage limit to open.
    fn finish(&self, s: &Session, turn: Turn) -> Result<(), String> {
        let events = self.events(s);
        let new = events.get(turn.lines..).unwrap_or_default();
        let failed = new.iter().any(|e| matches!(e, E::Error { .. }));
        let mut resets = new.iter().rev().find_map(|e| match e {
            E::Limit { resets_ms } if failed => Some(*resets_ms),
            _ => None,
        });
        let inbox = self.inbox();
        let key = s.order.key();
        let at = self.shared.board.state(&key);
        // A stopped order stays stopped and waits for nothing.
        // A time already past would try again at once, over and over.
        resets = resets
            .filter(|_| at != Some(State::Stopped))
            .map(|at| at.max(now_ms() + 60_000));
        if let Some(until) = resets {
            match &turn.msg.delivery {
                Some(d) => inbox.defer(&d.id, until)?,
                None => inbox.push(Delivery {
                    // One for each refused turn: several messages may wait for one reset.
                    id: format!("limit:{key}:{until}:{}", turn.lines),
                    job: Job::Message,
                    origin: Origin::Local,
                    order: Some(s.order.clone()),
                    code: lock(&s.code).clone(),
                    text: with_note(&turn.msg.text, AFTER_LIMIT),
                    files: Vec::new(),
                    sender_id: String::new(),
                    at_ms: now_ms(),
                    not_before_ms: until,
                    started: false,
                })?,
            }
            s.limited.store(true, Ordering::SeqCst);
        } else if let Some(d) = &turn.msg.delivery {
            // Its work leaves the inbox, so the PO must hear that it was not done.
            if failed && at != Some(State::Stopped) {
                let id = format!("failed:{}:{}", d.id, turn.lines);
                self.tell(s, id, "donai.turn_failed", "")?;
            }
            inbox.done(&d.id)?;
        }
        if matches!(at, Some(State::Running | State::Waiting)) {
            let next = if resets.is_some() {
                State::Waiting
            } else {
                State::Done
            };
            self.shared.board.set(&key, next)?;
        }
        Ok(())
    }

    /// A message of the PO.
    pub fn post(&self, s: &Session, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(());
        }
        if let Err(why) = self.shared.claude() {
            *lock(&s.notice) = Some(why.clone());
            return Err(why);
        }
        // The PO stepped in: fixing on its own starts counting again.
        self.shared.board.reset_rounds(&s.order.key())?;
        self.enqueue(s, text.to_owned())
    }

    fn enqueue(&self, s: &Session, text: String) -> Result<(), String> {
        s.limited.store(false, Ordering::SeqCst);
        lock(&s.queue).push_back(Msg {
            text,
            files: Vec::new(),
            delivery: None,
        });
        s.stuck.store(false, Ordering::SeqCst);
        *lock(&s.notice) = None;
        Ok(())
    }

    /// What kept the first message from starting may be gone.
    fn again(&self, s: &Session) {
        *lock(&s.notice) = None;
        s.stuck.store(false, Ordering::SeqCst);
    }

    fn state_of(&self, s: &Session) -> Option<ChatState> {
        s.pool.active().first().map(|(_, state)| *state)
    }

    /// Moves every session on: the board follows the turns, and a waiting message starts
    /// when a place is free.
    pub fn pump(&self) {
        let Ok(_one) = self.pumping.try_lock() else {
            return;
        };
        let all: Vec<Arc<Session>> = lock(&self.sessions).values().cloned().collect();
        let board = &self.shared.board;
        for s in &all {
            // Looked at once: a turn that ends during this pass is taken at the next one.
            let now = self.state_of(s);
            let ended = lock(&s.turn).clone();
            if now.is_none()
                && let Some(turn) = ended
            {
                // The turn keeps its work until the inbox has the outcome.
                match self.finish(s, turn) {
                    Ok(()) => *lock(&s.turn) = None,
                    // Kept, and tried again: the work must not be handed out a second time.
                    Err(e) => *lock(&s.notice) = Some(e),
                }
            }
            let key = s.order.key();
            let at = board.state(&key);
            let next = match (now, at) {
                (Some(ChatState::WaitingConfirm), Some(State::Running)) => Some(State::Waiting),
                (Some(ChatState::Running), Some(State::Waiting)) => Some(State::Running),
                (None, Some(State::Running | State::Waiting))
                    if !s.limited.load(Ordering::SeqCst) =>
                {
                    Some(State::Done)
                }
                _ => None,
            };
            if let Some(next) = next {
                // With no place free the order stays as it was until the next look.
                let _ = board.set(&key, next);
            }
        }
        for s in &all {
            if s.stuck.load(Ordering::SeqCst)
                || self.state_of(s).is_some()
                // Its last turn is not written down yet.
                || lock(&s.turn).is_some()
                || lock(&s.queue).is_empty()
            {
                continue;
            }
            match board.start(&s.order.key()) {
                Ok(Slot::Run) => {}
                Ok(Slot::Queued) => continue,
                Err(e) => {
                    *lock(&s.notice) = Some(e);
                    continue;
                }
            }
            if let Err(e) = self.run(s) {
                s.stuck.store(true, Ordering::SeqCst);
                let waiting = lock(&s.queue).front().and_then(|m| m.delivery.clone());
                if let Some(d) = waiting
                    && let Err(why) =
                        self.tell(s, format!("stuck:{}", d.id), "donai.turn_stuck", &e)
                {
                    eprintln!("intake: {why}");
                }
                *lock(&s.notice) = Some(e);
                let _ = board.set(&s.order.key(), State::Done);
            }
        }
    }

    /// Starts the turn of the first waiting message.
    fn run(&self, s: &Session) -> Result<(), String> {
        // Taken from Teams: not once the switch is off or the sender off the list.
        let settings = Settings::load(&self.shared.data_dir);
        lock(&s.queue).retain(|m| {
            (m.delivery.as_ref()).is_none_or(|d| {
                d.origin != Origin::Teams || settings.auto && settings.allows(&d.sender_id)
            })
        });
        let Some(msg) = lock(&s.queue).front().cloned() else {
            let _ = self.shared.board.set(&s.order.key(), State::Done);
            return Ok(());
        };
        // Whose prices and standards it works to is settled before anything is read (G30).
        let data_dir = &self.shared.data_dir;
        if let Some(company) = cong_ty::for_turn(data_dir, &s.order)?
            && let Some(skill) = msg.text.strip_prefix('/')
            && let Some(book) = Companies::new(data_dir).read()?
        {
            let skill = skill.split_whitespace().next().unwrap_or_default();
            let skill = skill.rsplit(':').next().unwrap_or(skill);
            cong_ty::skill_fits(&book, &cong_ty::plugin_ids(data_dir), skill, &company.ma)?;
        }
        let chat = ensure_chat(&self.shared.data_dir, &s.order)?;
        let folder = s.order.folder(&self.shared.data_dir);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        // New work from outside may come with new files on the order.
        if msg.delivery.is_some() {
            s.fetched.store(false, Ordering::SeqCst);
        }
        let mut got = Vec::new();
        if !s.fetched.swap(true, Ordering::SeqCst) {
            match s.teams().fetch_files(&folder) {
                Ok(names) => got = names,
                Err(why) => {
                    s.fetched.store(false, Ordering::SeqCst);
                    self.note(s, &t("order.ai.no_files").replace("{why}", &why));
                }
            }
        }
        let mut text = msg.text.clone();
        for f in &msg.files {
            match s.teams().fetch_message_file(&folder, &f.name, &f.url) {
                Ok(name) => got.extend(name),
                Err(why) => self.note(s, &t("order.ai.no_files").replace("{why}", &why)),
            }
        }
        for name in ahw_core::order_copy::take_untold(&folder) {
            if !got.contains(&name) {
                got.push(name);
            }
        }
        // Not the first turn of the user's own work: all files are new then.
        let told = msg.delivery.is_some() || !self.events(s).is_empty();
        if told && !got.is_empty() {
            text = with_note(
                &text,
                &format!(
                    "Tệp mới trong thư mục đơn: {}",
                    got.join(", ").replace('@', "＠")
                ),
            );
        }
        if let Ok(info) = s.teams().order_info() {
            let level = info.level.as_deref();
            self.inbox().set_code(&s.order, &info.code, level)?;
        }
        // Searched here, not inside the pool, whose lock the tab needs.
        self.shared.find_python();
        let lines = self.events(s).len();
        if let Some(d) = &msg.delivery {
            self.inbox().start(&d.id)?;
        }
        s.pool
            .start_turn(&chat, &text, None)
            .map_err(|e| e.to_string())?;
        // Held by the turn before it leaves the line, so it is never seen as not held.
        *lock(&s.turn) = Some(Turn { msg, lines });
        lock(&s.queue).pop_front();
        Ok(())
    }

    /// A line of the app in the chat of the order.
    fn note(&self, s: &Session, text: &str) {
        let redactor = assistant::redactor_of(&self.shared.ctx);
        let root = s.order.chat_root(&self.shared.data_dir);
        let log = chat_of(&self.shared.data_dir, &s.order)
            .and_then(|id| Sessions::new(&root).with_redactor(redactor).open(&id).ok());
        if let Some(log) = log {
            // The line is only for reading; the chat goes on without it.
            let _ = log.append(&E::SystemNote {
                text: text.to_owned(),
            });
        }
    }

    fn lines(&self, s: &Session) -> (Vec<Line>, BTreeMap<String, Arc<str>>) {
        let root = s.order.chat_root(&self.shared.data_dir);
        let Some(log) = chat_of(&self.shared.data_dir, &s.order)
            .and_then(|id| Sessions::new(&root).open(&id).ok())
        else {
            return Default::default();
        };
        let redactor = assistant::redactor_of(&self.shared.ctx);
        let lines = assistant::mask_lines(&redactor, log.events().unwrap_or_default());
        // Read once: a kept picture never changes.
        let mut kept = lock(&s.pictures);
        let mut wanted = Vec::new();
        for line in &lines {
            if let E::AskPictures { questions, .. } = &line.event
                && let Ok(mut q) = ask::parse(&serde_json::json!({ "questions": questions }))
            {
                wanted.extend(ask::pictures_mut(&mut q).filter_map(|(_, p)| p.file.clone()));
            }
        }
        for file in wanted {
            if !kept.contains_key(&file)
                && let Some(url) = log.picture_url(&file)
            {
                kept.insert(file, url.into());
            }
        }
        (lines, kept.clone())
    }

    fn records(&self) -> Result<Vec<Record>, String> {
        Ok(Outbox::open(&outbox_dir(&self.shared.data_dir))?.records())
    }

    /// Has the limits of Claude Code read again when they are old for what is on screen.
    pub fn ask_limits(&self, running: bool, looking: bool) {
        if let Some(a) = self.assistant() {
            let age = assistant::limits_age(looking, running);
            a.claude()
                .ask(&self.shared.data_dir, assistant::Tab::Claude, age);
        }
    }

    pub fn view(&self, s: &Session) -> PaneView {
        let key = s.order.key();
        // The tab says at once what is missing, not only after a press.
        if !s.looked.swap(true, Ordering::SeqCst) {
            let missing =
                self.shared.claude().err().or_else(|| {
                    (!self.shared.has_skill()).then(|| t("order.ai.no_skill").to_owned())
                });
            if missing.is_some() {
                *lock(&s.notice) = missing;
            }
        }
        let (lines, pictures) = self.lines(s);
        let running = self.state_of(s).is_some();
        let cards: Vec<_> = s.pool.pending_cards().into_iter().map(|c| c.card).collect();
        let mut notice = lock(&s.notice).clone();
        let records = self.records().unwrap_or_else(|e| {
            notice = Some(e);
            Vec::new()
        });
        let mine: Vec<&Record> = records.iter().filter(|r| r.order == key).collect();
        let sends: Vec<SendCard> = (mine.iter())
            .filter(|r| matches!(r.status, Sent::Waiting | Sent::Unknown | Sent::Failed))
            .map(|r| SendCard {
                id: r.id.clone(),
                kind: r.kind,
                status: r.status.clone(),
                to: r.tags.clone(),
                text: r.text.clone(),
                files: (r.files.iter())
                    .filter_map(|f| Some(f.file_name()?.to_string_lossy().into_owned()))
                    .collect(),
                pictures: s.send_pictures(&r.files),
                columns: r
                    .columns
                    .iter()
                    .map(|(a, b)| (a.clone(), b.clone()))
                    .collect(),
                // Another send of this kind may have arrived.
                warn: mine
                    .iter()
                    .any(|o| o.kind == r.kind && o.unsure_ms.is_some()),
            })
            .collect();
        let queued: Vec<String> = lock(&s.queue).iter().map(|m| m.text.clone()).collect();
        let in_line = !queued.is_empty() && self.shared.board.state(&key) == Some(State::Queued);
        let started = !lines.is_empty() || running || !queued.is_empty();
        let status = if !cards.is_empty() || !sends.is_empty() {
            Status::ForYou
        } else if in_line {
            Status::Queued
        } else if running {
            Status::Running
        } else if started {
            Status::Idle
        } else {
            Status::None
        };
        let model = AssistantSettings::load(&self.shared.data_dir)
            .unwrap_or_default()
            .model;
        let assistant = self.assistant();
        let engines = (assistant.as_ref()).map_or_else(Default::default, |a| a.claude().engines());
        let model = assistant::order_model_name(&engines, model.as_deref());
        let chat = assistant::order_chat_key(&s.order);
        let mark = assistant.as_ref().and_then(|a| a.heat_at(&chat, now_ms()));
        let can_ping = (assistant.as_ref()).is_some_and(|a| a.claude().can_ping(&chat));
        let warm_hours = AssistantSettings::load(&self.shared.data_dir)
            .unwrap_or_default()
            .warm_hours;
        let company = self.company_of(s).unwrap_or_else(|why| {
            notice = Some(why);
            None
        });
        PaneView {
            company,
            mark,
            can_ping,
            warm_hours,
            heat_open: false,
            lines,
            running,
            status,
            queued,
            cards,
            sends,
            pictures,
            started,
            notice,
            watch: self.watched(&key),
            quota: assistant::claude_quota(&engines.claude, &model, now_ms()),
            quota_open: false,
            model,
        }
    }

    /// What the tab says of the company of the order; `None` when the app has no companies.
    fn company_of(&self, s: &Session) -> Result<Option<CompanyView>, String> {
        let data_dir = &self.shared.data_dir;
        let Some(book) = Companies::new(data_dir).read()? else {
            return Ok(None);
        };
        let now = book.of_order(&s.order).map(|c| c.ma.clone());
        let begun = cong_ty::pinned(data_dir, &s.order);
        Ok(Some(CompanyView {
            moved: begun.is_some_and(|b| now.as_ref() != Some(&b)),
            now,
            all: book.ds.into_iter().map(|c| (c.ma, c.ten)).collect(),
        }))
    }

    pub fn act(&self, s: &Session, act: PaneAct) -> Result<(), String> {
        match act {
            // The window keeps what is typed and what is open.
            PaneAct::Input(_) | PaneAct::Explain | PaneAct::Quota => Ok(()),
            PaneAct::Keep(on) => {
                let Some(assistant) = self.assistant() else {
                    return Ok(());
                };
                assistant.set_keep(&assistant::order_chat_key(&s.order), on)?;
                if on {
                    assistant.start_warmer();
                }
                Ok(())
            }
            PaneAct::Company(ma) => {
                (Companies::new(&self.shared.data_dir))
                    .update(|b| b.set_order(&s.order, Some(&ma)))?;
                self.again(s);
                Ok(())
            }
            PaneAct::NewChat => {
                if self.state_of(s).is_some() {
                    return Err(t("order.ai.new_chat_busy").to_owned());
                }
                cong_ty::new_chat(&self.shared.data_dir, &s.order)?;
                self.again(s);
                Ok(())
            }
            PaneAct::Start => self.start(s),
            PaneAct::Send(text) => self.post(s, &text),
            PaneAct::Stop => {
                if let Some(chat) = chat_of(&self.shared.data_dir, &s.order) {
                    s.pool.stop(&chat);
                }
                Ok(())
            }
            PaneAct::Decide(card, decision) => self.decide(s, &card, decision),
            PaneAct::AskOwner(card) => self.ask_owner(s, &card),
            PaneAct::Approve(id) => self.approve(s, &id),
            PaneAct::Reject(id) => Outbox::open(&outbox_dir(&self.shared.data_dir))?.reject(&id),
            PaneAct::DropQueued(at) => {
                let gone = lock(&s.queue).remove(at);
                if let Some(d) = gone.and_then(|m| m.delivery) {
                    self.inbox().done(&d.id)?;
                }
                s.stuck.store(false, Ordering::SeqCst);
                Ok(())
            }
        }
    }

    /// Answers a card. A session that waited takes its place on the board again first.
    fn decide(&self, s: &Session, card: &str, decision: Decision) -> Result<(), String> {
        let key = s.order.key();
        if self.shared.board.state(&key) == Some(State::Waiting)
            && self.shared.board.set(&key, State::Running).is_err()
        {
            return Err(t("order.ai.full").replace("{n}", &MAX_RUNNING.to_string()));
        }
        let chat = chat_of(&self.shared.data_dir, &s.order).unwrap_or_default();
        if s.pool.decide(&chat, card, decision) {
            Ok(())
        } else {
            Err(t("order.ai.stale").to_owned())
        }
    }

    /// The button of a question card: the question goes to the person in charge, through the
    /// gate, and the session is told so.
    fn ask_owner(&self, s: &Session, card: &str) -> Result<(), String> {
        let found = (s.pool.pending_cards().into_iter())
            .find(|c| c.card.id == card && c.card.tool == ASK_USER)
            .ok_or_else(|| t("order.ai.stale").to_owned())?;
        let questions = ask::parse(&found.card.args)?;
        let files = s
            .order
            .chat_root(&self.shared.data_dir)
            .join("assistant")
            .join("sessions")
            .join(&found.chat)
            .join("files");
        let desk = Desk::new(
            s.order.clone(),
            &self.shared.data_dir,
            Arc::new(s.teams()),
            Arc::clone(&self.shared.board),
        );
        let said = ask_owner(&desk, &questions, &files)?;
        let answer = t("order.ai.owner_answer").replace("{said}", &said);
        let answers = vec![vec![answer]; questions.len()];
        self.decide(s, card, Decision::Answer(answers))
    }

    /// "Gửi" on an approval card.
    fn approve(&self, s: &Session, id: &str) -> Result<(), String> {
        let teams = s.teams();
        let outbox = Outbox::open(&outbox_dir(&self.shared.data_dir))?;
        let outcome = outbox.approve(id, &teams, now_ms());
        for warning in teams.take_warnings() {
            self.note(s, &warning);
        }
        match outcome? {
            Outcome::Sent | Outcome::AlreadySent => {
                self.note(s, t("order.ai.sent_note"));
                Ok(())
            }
            Outcome::Failed(why) => Err(t("order.ai.send_failed").replace("{why}", &why)),
            Outcome::Unknown(_) => Err(t("order.ai.send_unknown").to_owned()),
            Outcome::InProgress(_) | Outcome::Waiting(_) => Ok(()),
        }
    }
}

/// The `data:` address of a picture file; `None` for another kind, and for one too big to show.
fn picture_url(path: &Path) -> Option<Arc<str>> {
    const MAX: u64 = 10 << 20;
    let mime = match path.extension()?.to_str()?.to_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return None,
    };
    if fs::metadata(path).ok()?.len() > MAX {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    Some(format!("data:{mime};base64,{}", base64(&bytes)).into())
}

/// Makes the agent of one turn of one order: always an order session, in the order folder
/// and those of Settings, on Claude Code in mode Auto.
fn maker(
    shared: Arc<Shared>,
    order: OrderRef,
    plugin: Arc<Mutex<Arc<dyn PluginRun>>>,
) -> MakeAgent {
    Arc::new(move |parts| {
        let program = shared.claude()?;
        let settings = AssistantSettings::load(&shared.data_dir).unwrap_or_default();
        let open = Arc::clone(&lock(&shared.open));
        let engine = Engine {
            cli: open(program),
            model: (settings.model.as_deref())
                .and_then(assistant::claude_alias)
                .filter(|a| !a.is_empty()),
            effort: Some(settings.effort()),
            mode: Mode::Auto,
            dirs: vec![order.folder(&shared.data_dir)],
        };
        let teams = Arc::new(Teams::new(Arc::clone(&lock(&plugin)), order.clone()));
        let mut desk = Desk::new(
            order.clone(),
            &shared.data_dir,
            teams,
            Arc::clone(&shared.board),
        );
        // The one the chat was begun for, also when the list has moved on.
        if let Some(book) = Companies::new(&shared.data_dir).read()?
            && let Some(ma) = cong_ty::pinned(&shared.data_dir, &order)
            && let Some(company) = book.ds.into_iter().find(|c| c.ma == ma)
        {
            desk = desk.with_company(shared.ctx.clone(), company);
        }
        let desk = Arc::new(desk);
        let redactor = assistant::redactor_of(&shared.ctx);
        let tools = Arc::new(Tools::new(
            shared.ctx.clone(),
            &shared.data_dir,
            Arc::new(NoHost),
        ));
        let (def, provider) = assistant::claude_placeholder();
        let log = parts.log.with_redactor(Arc::clone(&redactor));
        if let Some(assistant) = lock(&shared.warm).as_ref() {
            assistant
                .claude()
                .record_engine(&assistant::order_chat_key(&order), engine.clone());
        }
        Ok(Agent::new(
            shared.ctx.clone(),
            &shared.data_dir,
            tools,
            def,
            provider,
            settings,
            log,
        )
        .with_redactor(redactor)
        .with_confirmer(parts.confirmer)
        .with_questions()
        .with_claude(engine)
        .with_order(order_session(desk))
        .with_pictures(picture_folders(&shared.data_dir, &order))
        .with_python(shared.find_python())
        .with_work_wait(*lock(&shared.work_wait))
        // Read for every turn: a change in Settings counts from the next message.
        .with_folders(Settings::load(&shared.data_dir).folders))
    })
}

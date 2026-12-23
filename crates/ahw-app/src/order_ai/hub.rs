//! The order sessions of the app (G19 batch 3): one for every order, kept while the app runs.
//! This is the only place that runs a chat of an order, and it always makes the agent with
//! `Agent::with_order`. The sessions share one board (at most five run at once).

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ahw_core::assistant::AssistantSettings;
use ahw_core::assistant::agent::Agent;
use ahw_core::assistant::ask::{self, ASK_USER};
use ahw_core::assistant::confirm::Decision;
use ahw_core::assistant::hub::FlowHub;
use ahw_core::assistant::pool::{ChatPool, ChatState, MakeAgent};
use ahw_core::assistant::session::{Line, SessionEvent as E, Sessions};
use ahw_core::assistant::tools::{Host as ToolHost, Tools};
use ahw_core::claude::{self, Engine, Mode};
use ahw_core::command::Editor;
use ahw_core::context::Context;
use ahw_core::donai::board::{Board, MAX_RUNNING, Slot, State};
use ahw_core::donai::order::{OrderRef, chat_of, ensure_chat};
use ahw_core::donai::outbox::{Outbox, Outcome, Record, Status as Sent};
use ahw_core::donai::teams::{PluginRun, Teams};
use ahw_core::donai::tools::{Desk, ask_owner, order_session, outbox_dir};
use ahw_core::host::Host as Engines;
use ahw_core::types::PortTypes;

use super::{PaneAct, PaneView, SendCard, Status};
use crate::assistant::{self, ClaudeLook, ClaudeOpen, ClaudeStatus};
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

/// What the hub and the makers of its agents share.
struct Shared {
    data_dir: PathBuf,
    ctx: Context,
    look: Mutex<ClaudeLook>,
    open: Mutex<ClaudeOpen>,
    /// Set by a test; else the folders of Claude Code are looked at.
    skill: Mutex<Option<bool>>,
    board: Arc<Board>,
}

impl Shared {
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
    queue: Mutex<VecDeque<String>>,
    /// The first of `queue` could not start; the next message of the PO tries again.
    stuck: AtomicBool,
    fetched: AtomicBool,
    /// Claude Code and the skill were looked for once.
    looked: AtomicBool,
    notice: Mutex<Option<String>>,
    pictures: Mutex<BTreeMap<String, Arc<str>>>,
}

impl Session {
    #[cfg(test)]
    pub fn order(&self) -> &OrderRef {
        &self.order
    }

    fn teams(&self) -> Teams {
        Teams::new(Arc::clone(&lock(&self.plugin)), self.order.clone())
    }
}

pub struct OrderAi {
    shared: Arc<Shared>,
    sessions: Mutex<BTreeMap<String, Arc<Session>>>,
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
            }),
            sessions: Mutex::default(),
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
            stuck: AtomicBool::new(false),
            fetched: AtomicBool::new(false),
            looked: AtomicBool::new(false),
            notice: Mutex::default(),
            pictures: Mutex::default(),
        });
        all.insert(key, Arc::clone(&s));
        s
    }

    /// "Làm đơn".
    pub fn start(&self, s: &Session) -> Result<(), String> {
        let checked = self.shared.claude().and_then(|_| {
            if self.shared.has_skill() {
                Ok(())
            } else {
                Err(t("order.ai.no_skill").to_owned())
            }
        });
        if let Err(why) = checked {
            *lock(&s.notice) = Some(why.clone());
            return Err(why);
        }
        let code = lock(&s.code).clone();
        self.enqueue(s, format!("/{SKILL} {code}"))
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
        lock(&s.queue).push_back(text);
        s.stuck.store(false, Ordering::SeqCst);
        *lock(&s.notice) = None;
        Ok(())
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
            let key = s.order.key();
            let at = board.state(&key);
            let next = match (self.state_of(s), at) {
                (Some(ChatState::WaitingConfirm), Some(State::Running)) => Some(State::Waiting),
                (Some(ChatState::Running), Some(State::Waiting)) => Some(State::Running),
                (None, Some(State::Running | State::Waiting)) => Some(State::Done),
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
                *lock(&s.notice) = Some(e);
                let _ = board.set(&s.order.key(), State::Done);
            }
        }
    }

    /// Starts the turn of the first waiting message.
    fn run(&self, s: &Session) -> Result<(), String> {
        let chat = ensure_chat(&self.shared.data_dir, &s.order)?;
        let folder = s.order.folder(&self.shared.data_dir);
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        if !s.fetched.swap(true, Ordering::SeqCst)
            && let Err(why) = s.teams().fetch_files(&folder)
        {
            s.fetched.store(false, Ordering::SeqCst);
            self.note(s, &t("order.ai.no_files").replace("{why}", &why));
        }
        let Some(text) = lock(&s.queue).front().cloned() else {
            return Ok(());
        };
        s.pool
            .start_turn(&chat, &text, None)
            .map_err(|e| e.to_string())?;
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
        let queued: Vec<String> = lock(&s.queue).iter().cloned().collect();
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
        PaneView {
            lines,
            running,
            status,
            queued,
            cards,
            sends,
            pictures,
            started,
            notice,
            model: (model.as_deref())
                .and_then(assistant::claude_model_name)
                .unwrap_or_default(),
        }
    }

    pub fn act(&self, s: &Session, act: PaneAct) -> Result<(), String> {
        match act {
            // The window keeps what is typed.
            PaneAct::Input(_) => Ok(()),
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
                lock(&s.queue).remove(at);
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

/// Makes the agent of one turn of one order: always an order session, in the order folder
/// only, on Claude Code in mode Auto.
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
            effort: settings.claude_effort.clone(),
            mode: Mode::Auto,
            dirs: vec![order.folder(&shared.data_dir)],
        };
        let teams = Arc::new(Teams::new(Arc::clone(&lock(&plugin)), order.clone()));
        let desk = Arc::new(Desk::new(
            order.clone(),
            &shared.data_dir,
            teams,
            Arc::clone(&shared.board),
        ));
        let redactor = assistant::redactor_of(&shared.ctx);
        let tools = Arc::new(Tools::new(
            shared.ctx.clone(),
            &shared.data_dir,
            Arc::new(NoHost),
        ));
        let (def, provider) = assistant::claude_placeholder();
        let log = parts.log.with_redactor(Arc::clone(&redactor));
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
        .with_order(order_session(desk)))
    })
}

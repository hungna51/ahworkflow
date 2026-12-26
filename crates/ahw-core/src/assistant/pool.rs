//! Many chats at once (G5d2 plan.md J9, J17). `ChatPool` knows every chat of the assistant, lets
//! at most [`MAX_RUNNING`] of them run a turn, stops one at a time, keeps a confirmation card
//! queue per chat, tells chats when their drafts collide at a merge, and, after the app was
//! closed in the middle of a turn, closes that turn in the log. The calls to a model still go
//! through `ai.limits` (the agent asks for a slot), so chats and `ai` blocks share one count.
// shortcut: chat names live in memory; the window keeps the ones the user typed
// (`assistant/chat-names.json`) and names the others from the first message when it starts.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde_json::Value;

use super::Redactor;
use super::agent::Agent;
use super::confirm::{Card, Confirmer, Decision, TIMEOUT};
use super::draft::Summary;
use super::hub::{ChatFlow, FlowAccess, FlowHub};
use super::inbox::{Inbox, Late};
use super::merge::{Blocked, BlockedBy, Merged, Winner, Writer};
use super::prompt::ScreenContext;
use super::rest::{Job, Rest};
use super::session::{SessionError, SessionEvent as E, SessionLog, Sessions};
use crate::ai::provider::ImagePart;
use crate::change::Change;
use crate::command::Command;
use crate::model::Workflow;

/// Chats that may run a turn at the same time (G5d2 Q8).
pub const MAX_RUNNING: usize = 3;

/// The line the log gets for a turn the app was closed in.
pub const INTERRUPTED: &str = "Bị ngắt khi đóng ứng dụng";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatState {
    Idle,
    Running,
    /// A turn waits for the user to answer a card; it counts as running.
    WaitingConfirm,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatInfo {
    pub id: String,
    pub name: String,
    pub state: ChatState,
    /// A draft of the chat is not merged yet.
    pub has_draft: bool,
}

/// A card and the chat that waits for it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatCard {
    pub chat: String,
    pub chat_name: String,
    pub card: Card,
}

/// A line for the interface's notification bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub chat: String,
    pub text: String,
}

#[derive(Debug, thiserror::Error)]
pub enum PoolError {
    /// The message comes back as it was; it was not written anywhere.
    #[error("đã đủ {max} cuộc đang chạy")]
    Full { max: usize, text: String },
    #[error("cuộc chat này đang chạy một lượt")]
    Busy(String),
    #[error(transparent)]
    Session(#[from] SessionError),
    #[error("{0}")]
    Setup(String),
}

/// What the maker of an agent gets for one turn of one chat.
pub struct Parts {
    pub name: String,
    pub log: SessionLog,
    /// Give it to the `Tools` (`with_flow`) and the `Agent` (`with_flow`).
    pub flow: Arc<dyn FlowAccess>,
    /// Give it to the `Agent` (`with_confirmer`): the chat's own cards.
    pub confirmer: Arc<Confirmer>,
}

pub type MakeAgent = Arc<dyn Fn(Parts) -> Result<Agent, String> + Send + Sync>;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// What the chats share: names, lines waiting for the next turn, the notification bar.
struct Shared {
    sessions: Sessions,
    redactor: Option<Arc<Redactor>>,
    names: Mutex<HashMap<String, String>>,
    next_turn: Mutex<HashMap<String, Vec<String>>>,
    notices: Mutex<Vec<Notice>>,
}

impl Shared {
    fn name(&self, chat: &str) -> String {
        lock(&self.names)
            .get(chat)
            .cloned()
            .unwrap_or_else(|| chat.to_owned())
    }

    /// `text` with every key masked, when the pool has a redactor.
    fn masked(&self, text: &str) -> String {
        match &self.redactor {
            Some(r) => r.redact(text),
            None => text.to_owned(),
        }
    }

    fn note(&self, chat: &str, text: &str) {
        if let Ok(log) = self.sessions.open(chat) {
            // The chat shows the line; a log that cannot be written has nothing else to tell.
            let _ = log.append(&E::SystemNote {
                text: self.masked(text),
            });
        }
    }

    /// Tells the chats a merge of `merger` settled keys that both sides had changed.
    fn conflicts(&self, merger: &str, dir: &Path, merged: &Merged) {
        let wf = dir.file_name().unwrap_or_default().to_string_lossy();
        let me = self.name(merger);
        for c in &merged.conflicts {
            let what = c.key.describe();
            let (old, new) = (show(&c.live), show(&c.draft));
            match c.winner {
                Winner::Draft => {
                    let other = match &c.live_writer {
                        Writer::Chat(id) if id != merger => Some(id.as_str()),
                        _ => None,
                    };
                    let over = other.map_or(String::new(), |o| {
                        format!(" (thay giá trị của cuộc «{}»)", self.name(o))
                    });
                    self.note(
                        merger,
                        &format!("Xung đột ở `{wf}`, {what}: giá trị cũ {old}, nay {new}{over}."),
                    );
                    if let Some(o) = other {
                        let line =
                            format!("Cuộc «{me}» đã đổi {what} ở `{wf}` từ {old} thành {new}.");
                        self.note(o, &line);
                        lock(&self.next_turn)
                            .entry(o.to_owned())
                            .or_default()
                            .push(self.masked(&line));
                    }
                }
                Winner::Live => {
                    let by = match &c.live_writer {
                        Writer::User => "người dùng".to_owned(),
                        Writer::Chat(id) => format!("cuộc «{}»", self.name(id)),
                    };
                    let text = format!(
                        "Xung đột ở `{wf}`, {what}: giữ giá trị {old} của {by}, bỏ giá trị {new} của cuộc này."
                    );
                    self.note(merger, &text);
                    if c.live_writer == Writer::User {
                        self.notice(merger, format!("Cuộc «{me}»: {text}"));
                    }
                }
            }
        }
    }

    fn notice(&self, chat: &str, text: String) {
        let text = match &self.redactor {
            Some(r) => r.redact(&text),
            None => text,
        };
        lock(&self.notices).push(Notice {
            chat: chat.to_owned(),
            text,
        });
    }
}

/// The log stops in the middle of a turn: a turn runs now, or the app was closed in one.
pub fn mid_turn(lines: &[super::session::Line]) -> bool {
    let last = (lines.iter().map(|l| &l.event)).rfind(|e| !matches!(e, E::SystemNote { .. }));
    !matches!(
        last,
        None | Some(E::Assistant { .. } | E::Error { .. } | E::Cancelled | E::Engine { .. })
    )
}

fn show(v: &Option<Value>) -> String {
    match v {
        None => "(không có)".to_owned(),
        Some(Value::String(s)) => format!("`{s}`"),
        Some(v) => format!("`{v}`"),
    }
}

/// A chat's flow with a watch on its merges: conflicts go to the other chats.
struct Watched {
    inner: Arc<ChatFlow>,
    shared: Arc<Shared>,
    chat: String,
}

impl FlowAccess for Watched {
    fn workflow(&self, dir: &Path) -> Result<Workflow, String> {
        self.inner.workflow(dir)
    }
    fn apply_drag(&self, dir: &Path, cmd: Command, drag: Option<u64>) -> Result<Change, String> {
        self.inner.apply_drag(dir, cmd, drag)
    }
    fn assign_model(&self, dir: &Path, block: &str, model: &str) -> Result<(), String> {
        self.inner.assign_model(dir, block, model)
    }
    fn drafts(&self) -> Vec<PathBuf> {
        self.inner.drafts()
    }
    fn undo(&self, dir: &Path) -> Result<bool, String> {
        self.inner.undo(dir)
    }
    fn redo(&self, dir: &Path) -> Result<bool, String> {
        self.inner.redo(dir)
    }
    fn merge_now(&self, dir: &Path) -> Result<Option<Merged>, Blocked> {
        let merged = self.inner.merge_now(dir)?;
        if let Some(m) = &merged {
            self.shared.conflicts(&self.chat, dir, m);
        }
        Ok(merged)
    }
    fn discard(&self, dir: &Path) -> bool {
        self.inner.discard(dir)
    }
}

struct Turn {
    cancel: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
}

/// Sets the flag when the turn's thread ends, even by a panic.
struct Finish(Arc<AtomicBool>);

impl Drop for Finish {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

struct Chat {
    inner: Arc<ChatFlow>,
    flow: Arc<dyn FlowAccess>,
    confirmer: Arc<Confirmer>,
    inbox: Arc<Inbox>,
    rest: Arc<Rest>,
    turn: Option<Turn>,
}

impl Chat {
    fn active(&self) -> bool {
        self.turn
            .as_ref()
            .is_some_and(|t| !t.done.load(Ordering::SeqCst))
    }

    fn state(&self) -> ChatState {
        match (self.active(), self.confirmer.pending().is_empty()) {
            (false, _) => ChatState::Idle,
            // Work behind the answer may still have a card.
            (true, false) => ChatState::WaitingConfirm,
            (true, true) if self.rest.resting() => ChatState::Idle,
            (true, true) => ChatState::Running,
        }
    }

    fn busy(&self) -> bool {
        self.state() != ChatState::Idle
    }
}

pub struct ChatPool {
    hub: Arc<FlowHub>,
    make: MakeAgent,
    shared: Arc<Shared>,
    confirm_timeout: std::time::Duration,
    /// A chat may rest while work goes on behind its answer.
    rests: bool,
    chats: Mutex<HashMap<String, Chat>>,
}

impl ChatPool {
    pub fn new(sessions: Sessions, hub: Arc<FlowHub>, make: MakeAgent) -> Self {
        Self {
            hub,
            make,
            shared: Arc::new(Shared {
                sessions,
                redactor: None,
                names: Mutex::default(),
                next_turn: Mutex::default(),
                notices: Mutex::default(),
            }),
            confirm_timeout: TIMEOUT,
            rests: false,
            chats: Mutex::default(),
        }
    }

    /// Masks the notification bar's lines (the logs are masked by `sessions`).
    pub fn with_redactor(mut self, redactor: Arc<Redactor>) -> Self {
        Arc::get_mut(&mut self.shared)
            .expect("the pool is not shared yet")
            .redactor = Some(redactor);
        self
    }

    /// Lets a chat give its answer while work goes on behind it (G25 article 24).
    pub fn with_rests(mut self) -> Self {
        self.rests = true;
        self
    }

    /// How long a card waits; set before any chat is used.
    pub fn with_confirm_timeout(mut self, timeout: std::time::Duration) -> Self {
        self.confirm_timeout = timeout;
        self
    }

    /// "Chat mới".
    pub fn new_chat(&self, name: &str) -> Result<String, PoolError> {
        let id = self.shared.sessions.create()?.id().to_owned();
        lock(&self.shared.names).insert(id.clone(), name.to_owned());
        Ok(id)
    }

    pub fn rename(&self, id: &str, name: &str) {
        lock(&self.shared.names).insert(id.to_owned(), name.to_owned());
        if let Some(c) = lock(&self.chats).get(id) {
            c.inner.rename(name);
        }
    }

    /// Every chat, newest first.
    pub fn list(&self) -> Result<Vec<ChatInfo>, PoolError> {
        let chats = lock(&self.chats);
        let sessions = self.shared.sessions.list()?;
        Ok(sessions
            .into_iter()
            .map(|s| {
                let (state, has_draft) = match chats.get(&s.id) {
                    Some(c) => (c.state(), !c.flow.drafts().is_empty()),
                    None => (ChatState::Idle, self.draft_on_disk(&s.id)),
                };
                let name = lock(&self.shared.names).get(&s.id).cloned();
                ChatInfo {
                    name: name.unwrap_or(if s.title.is_empty() {
                        s.id.clone()
                    } else {
                        s.title
                    }),
                    id: s.id,
                    state,
                    has_draft,
                }
            })
            .collect())
    }

    fn draft_on_disk(&self, id: &str) -> bool {
        let Ok(log) = self.shared.sessions.open(id) else {
            return false;
        };
        std::fs::read_dir(log.dir()).is_ok_and(|d| {
            d.flatten().any(|e| {
                let n = e.file_name();
                let n = n.to_string_lossy();
                n == "draft.json" || (n.starts_with("draft-") && n.ends_with(".json"))
            })
        })
    }

    /// The chat's entry, made on first use (its drafts on disk come back).
    fn entry<'a>(
        &self,
        chats: &'a mut HashMap<String, Chat>,
        id: &str,
    ) -> Result<&'a mut Chat, PoolError> {
        if !chats.contains_key(id) {
            let log = self.shared.sessions.open(id)?;
            let name = self.shared.name(id);
            let mut inner = ChatFlow::open(self.hub.clone(), log.dir(), id, &name)
                .map_err(|e| PoolError::Setup(e.to_string()))?;
            if let Some(r) = &self.shared.redactor {
                inner = inner.with_redactor(Arc::clone(r));
            }
            let inner = Arc::new(inner);
            let flow: Arc<dyn FlowAccess> = Arc::new(Watched {
                inner: Arc::clone(&inner),
                shared: Arc::clone(&self.shared),
                chat: id.to_owned(),
            });
            chats.insert(
                id.to_owned(),
                Chat {
                    inner,
                    flow,
                    confirmer: Arc::new(Confirmer::with_timeout(self.confirm_timeout)),
                    inbox: Arc::default(),
                    rest: Arc::default(),
                    turn: None,
                },
            );
        }
        Ok(chats.get_mut(id).expect("just made"))
    }

    /// The chat's way into the workflows.
    pub fn flow(&self, id: &str) -> Result<Arc<dyn FlowAccess>, PoolError> {
        Ok(Arc::clone(&self.entry(&mut lock(&self.chats), id)?.flow))
    }

    /// Starts one turn of chat `id` on its own thread. A full pool or a busy chat hands the
    /// message back and writes nothing.
    pub fn start_turn(
        &self,
        id: &str,
        text: &str,
        screen: Option<ScreenContext>,
    ) -> Result<(), PoolError> {
        self.start_turn_with(id, text, screen, Vec::new())
    }

    /// [`Self::start_turn`] with pictures attached to the message.
    pub fn start_turn_with(
        &self,
        id: &str,
        text: &str,
        screen: Option<ScreenContext>,
        images: Vec<ImagePart>,
    ) -> Result<(), PoolError> {
        let mut chats = lock(&self.chats);
        let running = chats.values().filter(|c| c.busy()).count();
        let chat = self.entry(&mut chats, id)?;
        if chat.active() {
            return Err(PoolError::Busy(id.to_owned()));
        }
        if running >= MAX_RUNNING {
            return Err(PoolError::Full {
                max: MAX_RUNNING,
                text: text.to_owned(),
            });
        }
        let log = self.shared.sessions.open(id)?;
        let agent = (self.make)(Parts {
            name: self.shared.name(id),
            log,
            flow: Arc::clone(&chat.flow),
            confirmer: Arc::clone(&chat.confirmer),
        })
        .map_err(PoolError::Setup)?;
        let notes = lock(&self.shared.next_turn).remove(id).unwrap_or_default();
        let agent = (agent.with_notes(notes))
            .with_images(images)
            .with_inbox(Arc::clone(&chat.inbox));
        let agent = match self.rests {
            true => agent.with_rest(Arc::clone(&chat.rest)),
            false => agent,
        };
        let (cancel, done) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        chat.turn = Some(Turn {
            cancel: Arc::clone(&cancel),
            done: Arc::clone(&done),
        });
        let text = text.to_owned();
        std::thread::spawn(move || {
            let _finish = Finish(done);
            // The outcome is in the chat log: the interface reads it from there.
            let _ = agent.run_turn_report(&text, screen.as_ref(), &cancel);
        });
        Ok(())
    }

    fn inbox(&self, id: &str) -> Option<Arc<Inbox>> {
        lock(&self.chats).get(id).map(|c| Arc::clone(&c.inbox))
    }

    /// Hands `late` to the turn chat `id` runs now; `false` when none takes it (none runs, or its
    /// model reads one message a turn).
    pub fn tell(&self, id: &str, late: Late) -> bool {
        self.inbox(id).is_some_and(|i| i.put(late))
    }

    /// What was sent in the turn that runs now and is not read yet.
    pub fn unread(&self, id: &str) -> Vec<(u64, String)> {
        self.inbox(id).map_or_else(Vec::new, |i| i.unread())
    }

    pub fn drop_unread(&self, id: &str, key: u64) -> bool {
        self.inbox(id).is_some_and(|i| i.drop_unread(key))
    }

    /// The messages turns ended without reading, each chat's in order, once.
    pub fn take_left(&self) -> Vec<(String, Vec<Late>)> {
        (lock(&self.chats).iter())
            .filter(|(_, c)| !c.active())
            .map(|(id, c)| (id.clone(), c.inbox.take_left()))
            .filter(|(_, left)| !left.is_empty())
            .collect()
    }

    /// The answer of chat `id` is given, and work goes on behind it: a message goes to the same
    /// Claude Code.
    pub fn resting(&self, id: &str) -> bool {
        (lock(&self.chats).get(id)).is_some_and(|c| c.active() && c.rest.resting())
    }

    /// What runs behind chat `id`.
    pub fn jobs(&self, id: &str) -> Vec<Job> {
        (lock(&self.chats).get(id)).map_or_else(Vec::new, |c| c.rest.jobs())
    }

    /// What runs behind any chat: all of it ends with the app.
    pub fn all_jobs(&self) -> Vec<Job> {
        (lock(&self.chats).values())
            .flat_map(|c| c.rest.jobs())
            .collect()
    }

    pub fn stop_job(&self, id: &str, job: &str) -> bool {
        (lock(&self.chats).get(id)).is_some_and(|c| c.rest.stop(job))
    }

    /// Stops the turn of chat `id` only; `false` when it runs none.
    pub fn stop(&self, id: &str) -> bool {
        match lock(&self.chats).get(id) {
            Some(c) if c.active() => {
                if let Some(t) = &c.turn {
                    t.cancel.store(true, Ordering::SeqCst);
                }
                true
            }
            _ => false,
        }
    }

    /// The cards waiting now, each with the chat that waits.
    pub fn pending_cards(&self) -> Vec<ChatCard> {
        let chats = lock(&self.chats);
        let mut ids: Vec<_> = chats.keys().cloned().collect();
        ids.sort();
        ids.into_iter()
            .flat_map(|id| {
                let chat_name = self.shared.name(&id);
                chats[&id]
                    .confirmer
                    .pending()
                    .into_iter()
                    .map(move |card| ChatCard {
                        chat: id.clone(),
                        chat_name: chat_name.clone(),
                        card,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// Answers card `card` of chat `chat`; card ids are only unique inside one chat.
    pub fn decide(&self, chat: &str, card: &str, decision: Decision) -> bool {
        let confirmer = lock(&self.chats)
            .get(chat)
            .map(|c| Arc::clone(&c.confirmer));
        confirmer.is_some_and(|c| c.decide(card, decision))
    }

    /// Merges the draft of `dir` of chat `id` now (the "Gộp" button); `Ok(None)`: no draft.
    pub fn merge(&self, id: &str, dir: &Path) -> Result<Option<Merged>, Blocked> {
        let flow = self.flow(id).map_err(|e| Blocked {
            by: BlockedBy::Invalid,
            reason: e.to_string(),
        })?;
        flow.merge_now(dir)
    }

    /// Throws away the draft of `dir` of chat `id`.
    pub fn discard(&self, id: &str, dir: &Path) -> bool {
        self.flow(id).is_ok_and(|f| f.discard(dir))
    }

    /// The chats that run a turn now, with their state; no disk is read.
    pub fn active(&self) -> Vec<(String, ChatState)> {
        let chats = lock(&self.chats);
        let mut busy: Vec<_> = (chats.iter())
            .filter(|(_, c)| c.busy())
            .map(|(id, c)| (id.clone(), c.state()))
            .collect();
        busy.sort_by(|a, b| a.0.cmp(&b.0));
        busy
    }

    /// The drafts of chat `id` not merged yet, for the draft card: `(workflow folder, number of
    /// changes, summary)`. The drafts of a chat the app has not touched since it opened load here.
    pub fn drafts(&self, id: &str) -> Vec<(PathBuf, usize, Summary)> {
        let mut chats = lock(&self.chats);
        (self.entry(&mut chats, id)).map_or_else(|_| Vec::new(), |c| c.inner.pending())
    }

    /// The lines for the notification bar since the last call.
    pub fn take_notices(&self) -> Vec<Notice> {
        std::mem::take(&mut lock(&self.shared.notices))
    }

    /// After the app opened again: a chat whose log stops in the middle of a turn gets an
    /// `error` line and is idle. Its draft stays; nothing is merged here. Returns those chats.
    pub fn recover(&self) -> Result<Vec<String>, PoolError> {
        let mut cut = Vec::new();
        for info in self.shared.sessions.list()? {
            let log = self.shared.sessions.open(&info.id)?;
            if mid_turn(&log.events()?) {
                log.append(&E::Error {
                    text: INTERRUPTED.into(),
                })?;
                cut.push(info.id);
            }
        }
        Ok(cut)
    }
}

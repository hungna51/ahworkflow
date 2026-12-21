//! Kept conversations of the `ai` block (G12 plan K1 to K6, K16, K18): the turns of one
//! (module, key) saved under `state/conversations/<module>/<hash of key>.json`, so a later job
//! of the same key goes on from them for up to `keep_hours`.
//!
//! Nothing here is read or written while the module does not keep (spec item 1).

use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ai::models::{ModelDef, Models};
use crate::ai::provider::{Message, ToolCall};
use crate::assistant::Redactor;
use crate::context::{Context, Registration};
use crate::model::Workflow;
use crate::store::write_atomic;

/// Longest key, in characters (spec item 3).
pub const KEY_MAX: usize = 200;
/// Largest conversation file (spec item 17).
pub const MAX_BYTES: u64 = 10 * 1024 * 1024;
pub const DEFAULT_HOURS: u64 = 8;
pub const HOUR_MS: u64 = 3_600_000;
/// How often a job waiting for a key looks at its cancel flag (spec item 14 wants 2 seconds).
const LOCK_POLL: Duration = Duration::from_millis(100);

/// Where the module gets "now" from: the system clock, or a fake one in tests (N11).
pub trait Clock: Send + Sync {
    fn now_ms(&self) -> u64;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        since.map_or(0, |d| d.as_millis() as u64)
    }
}

/// A clock that moves only when told to.
#[derive(Debug, Default)]
pub struct FakeClock(AtomicU64);

impl FakeClock {
    pub fn new(ms: u64) -> Self {
        Self(AtomicU64::new(ms))
    }

    pub fn set(&self, ms: u64) {
        self.0.store(ms, Ordering::SeqCst);
    }

    pub fn advance(&self, ms: u64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now_ms(&self) -> u64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct ClockService(Arc<dyn Clock>);

/// Makes `clock` the clock of every block and engine that runs on `ctx`.
pub fn provide_clock(ctx: &Context, clock: Arc<dyn Clock>) -> Registration {
    ctx.provide("ai.clock", ClockService(clock))
}

/// The clock of `ctx`; the system clock when none was provided.
pub fn clock(ctx: &Context) -> Arc<dyn Clock> {
    match ctx.service::<ClockService>("ai.clock") {
        Some(c) => Arc::clone(&c.0),
        None => Arc::new(SystemClock),
    }
}

/// A message as it is kept on disk. `Message` has no `Serialize` (locked tests build it), so
/// it is copied here and back. A `Summary` stands for older turns cut by `keep_compact`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum SavedMessage {
    User {
        text: String,
    },
    Summary {
        text: String,
    },
    Assistant {
        text: String,
        tool_calls: Vec<SavedCall>,
    },
    Tool {
        id: String,
        content: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedCall {
    pub id: String,
    pub name: String,
    pub input: Value,
}

/// What the model is told in place of the turns a summary stands for.
const SUMMARY_LEAD: &str = "Tóm tắt phần đầu của hội thoại này:\n";

impl SavedMessage {
    pub fn from_message(m: &Message) -> Self {
        match m {
            Message::User(text) | Message::UserParts { text, .. } => {
                Self::User { text: text.clone() }
            }
            Message::Assistant { text, tool_calls } => Self::Assistant {
                text: text.clone(),
                tool_calls: (tool_calls.iter())
                    .map(|c| SavedCall {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        input: c.input.clone(),
                    })
                    .collect(),
            },
            Message::Tool { id, content } => Self::Tool {
                id: id.clone(),
                content: content.clone(),
            },
        }
    }

    pub fn to_message(&self) -> Message {
        match self {
            Self::User { text } => Message::User(text.clone()),
            Self::Summary { text } => Message::User(format!("{SUMMARY_LEAD}{text}")),
            Self::Assistant { text, tool_calls } => Message::Assistant {
                text: text.clone(),
                tool_calls: (tool_calls.iter())
                    .map(|c| ToolCall {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        input: c.input.clone(),
                    })
                    .collect(),
            },
            Self::Tool { id, content } => Message::Tool {
                id: id.clone(),
                content: content.clone(),
            },
        }
    }
}

/// One turn of a `cli` model: the session the CLI answered in. Only this is kept for `cli`: the
/// words are in the CLI's own store (G12 item 42).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CliTurn {
    pub job: String,
    pub session: String,
    /// `total_cost_usd` the CLI reported at the end of this turn (the whole session so far).
    #[serde(default)]
    pub total_usd: f64,
}

/// `state/conversations/<module>/<hash>.json` (K1, K2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub key: String,
    /// Model id of the module when the last turn was saved.
    pub model: String,
    pub tools_hash: String,
    /// `keep_hours` when the last turn was saved; the module's current value decides expiry.
    pub keep_hours: u64,
    pub updated_ms: u64,
    /// The job that made the last turn (K3).
    pub last_job: String,
    pub turns: Vec<SavedMessage>,
    /// What the last turn paid to write a cold cache again, USD (G12 item 47).
    #[serde(default)]
    pub cold_write_usd: f64,
    /// The warm-keeping of this conversation (G12 K2); set when a turn is saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keepwarm: Option<crate::ai::keepwarm::Warm>,
    /// The turns of a `cli` model (its `turns` stay empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sessions: Vec<CliTurn>,
    /// Why a `cli` conversation cannot be gone on in: `no_session`, `no_resume`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Conversation {
    /// How many turns the messages hold: one per prompt of a job.
    pub fn turn_count(&self) -> u64 {
        let users = self
            .turns
            .iter()
            .filter(|m| matches!(m, SavedMessage::User { .. }));
        users.count() as u64
    }

    /// Drops the last turn: everything from the last prompt on (K3).
    pub fn drop_last_turn(&mut self) {
        if self.turns.is_empty() {
            let job = self.last_job.clone();
            while self.sessions.last().is_some_and(|s| s.job == job) {
                self.sessions.pop();
            }
            return;
        }
        let last = self
            .turns
            .iter()
            .rposition(|m| matches!(m, SavedMessage::User { .. }));
        self.turns.truncate(last.unwrap_or(0));
    }
}

/// FNV-1a of `key` as a file name: a key can hold any character (as `engine/sourcing.rs`).
pub fn file_name(key: &str) -> String {
    let hash = (key.bytes()).fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}.json")
}

/// A hash of the set of tool names: the order and a name said twice do not count (item 56).
pub fn tools_hash(tools: &[String]) -> String {
    let mut names: Vec<&str> = tools.iter().map(String::as_str).collect();
    names.sort_unstable();
    names.dedup();
    file_name(&names.join("\n")).replace(".json", "")
}

pub fn module_dir(wf_dir: &Path, block: &str) -> PathBuf {
    wf_dir.join("state").join("conversations").join(block)
}

pub fn conversation_path(wf_dir: &Path, block: &str, key: &str) -> PathBuf {
    module_dir(wf_dir, block).join(file_name(key))
}

#[allow(clippy::large_enum_variant)]
pub enum Loaded {
    Missing,
    Found(Conversation),
    Unreadable,
}

/// The conversation in `path`. Anything that is there and not a conversation is `Unreadable`.
pub fn load(path: &Path) -> Loaded {
    match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(conv) => Loaded::Found(conv),
            Err(_) => Loaded::Unreadable,
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => Loaded::Missing,
        Err(_) => Loaded::Unreadable,
    }
}

/// Removes whatever is at `path`, file or folder; there being nothing is fine.
pub fn discard(path: &Path) {
    if path.is_dir() {
        let _ = fs::remove_dir_all(path);
    } else {
        let _ = fs::remove_file(path);
    }
}

/// Writes `bytes` (the conversation, already masked) in one step: the file is the old one or
/// the new one, never half of either (item 23).
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    write_atomic(path, bytes)
}

/// The key lock of a conversation (K6). It is let go when dropped; the file stays.
pub struct KeyLock {
    _file: File,
}

fn lock_path(conversation: &Path) -> PathBuf {
    conversation.with_extension("lock")
}

/// Waits for the lock of the conversation at `path`. `None` when `stopped` turned true while
/// waiting. The wait is not part of any job time limit: the caller starts its clock after.
pub fn lock(path: &Path, stopped: impl Fn() -> bool) -> io::Result<Option<KeyLock>> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock_path(path))?;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(KeyLock { _file: file })),
            Err(TryLockError::WouldBlock) if stopped() => return Ok(None),
            Err(TryLockError::WouldBlock) => thread::sleep(LOCK_POLL),
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
}

/// Whether a conversation last written at `updated_ms` is past `hours` at `now_ms`.
pub fn expired(updated_ms: u64, hours: u64, now_ms: u64) -> bool {
    now_ms.saturating_sub(updated_ms) > hours.saturating_mul(HOUR_MS)
}

/// How the next job meets a kept conversation.
#[allow(clippy::large_enum_variant)]
pub enum Start {
    Resume(Conversation),
    Fresh(&'static str),
}

/// Items 7, 8, 13, 18, 55: the conversation to go on from, or why to start fresh.
pub fn decide(
    loaded: Loaded,
    now_ms: u64,
    hours: u64,
    model: &str,
    tools_hash: &str,
    job: &str,
) -> Start {
    let mut conv = match loaded {
        Loaded::Missing => return Start::Fresh("none"),
        Loaded::Unreadable => return Start::Fresh("unreadable"),
        Loaded::Found(conv) => conv,
    };
    if expired(conv.updated_ms, hours, now_ms) {
        return Start::Fresh("expired");
    }
    if conv.model != model {
        return Start::Fresh("model_changed");
    }
    if conv.tools_hash != tools_hash {
        return Start::Fresh("tools_changed");
    }
    match conv.note.as_deref() {
        Some("no_session") => return Start::Fresh("no_session"),
        Some("no_resume") => return Start::Fresh("no_resume"),
        _ => {}
    }
    if conv.last_job == job {
        conv.drop_last_turn();
    }
    if conv.turns.is_empty() && conv.sessions.is_empty() {
        return Start::Fresh("none");
    }
    Start::Resume(conv)
}

/// `keep_hours` of block `id` in `wf`, else the default.
fn hours_of(block: &crate::model::Block) -> u64 {
    block
        .config
        .get("keep_hours")
        .and_then(Value::as_u64)
        .unwrap_or(DEFAULT_HOURS)
}

/// Items 12, 19: removes the conversations that ran out, and those of a module no longer in
/// the workflow. A conversation a job holds now is left to that job.
pub fn sweep(wf_dir: &Path, now_ms: u64) {
    let root = wf_dir.join("state").join("conversations");
    let Ok(modules) = fs::read_dir(&root) else {
        return;
    };
    let wf = Workflow::load(wf_dir).ok();
    for module in modules.flatten() {
        let (dir, name) = (
            module.path(),
            module.file_name().to_string_lossy().into_owned(),
        );
        if !dir.is_dir() {
            continue;
        }
        let block = wf
            .as_ref()
            .map(|w| w.blocks.iter().find(|b| b.id == name && b.kind == "ai"));
        if matches!(block, Some(None)) {
            let _ = fs::remove_dir_all(&dir);
            continue;
        }
        let hours = block.flatten().map_or(DEFAULT_HOURS, hours_of);
        for file in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Loaded::Found(conv) = load(&path) else {
                continue;
            };
            if !expired(conv.updated_ms, hours.max(1), now_ms) {
                continue;
            }
            // A job that holds the key is writing or about to: leave it.
            let Ok(Some(held)) = lock(&path, || true) else {
                continue;
            };
            discard(&path);
            drop(held);
        }
    }
}

/// Removes the conversation of (`block`, `key`), as a person asks (item 46, 53). Whether there
/// was one.
pub fn delete(wf_dir: &Path, block: &str, key: &str, now_ms: u64) -> io::Result<bool> {
    delete_with(wf_dir, block, key, now_ms, "deleted")
}

/// [`delete`] with the reason the warm-keeping is said to stop with.
pub fn delete_with(
    wf_dir: &Path,
    block: &str,
    key: &str,
    now_ms: u64,
    reason: &str,
) -> io::Result<bool> {
    let path = conversation_path(wf_dir, block, key);
    if let Loaded::Found(c) = load(&path)
        && c.keepwarm.as_ref().is_some_and(|w| w.state == "on")
    {
        crate::ai::keepwarm::log_stop(wf_dir, block, key, reason, now_ms);
    }
    if !path.exists() {
        return Ok(false);
    }
    match fs::remove_file(&path) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Removes every conversation of `block` (item 46). How many there were.
pub fn delete_all(wf_dir: &Path, block: &str, now_ms: u64) -> io::Result<usize> {
    let mut n = 0;
    for info in list(wf_dir, now_ms)
        .into_iter()
        .filter(|i| i.module == block)
    {
        n += usize::from(delete(wf_dir, block, &info.key, now_ms)?);
    }
    Ok(n)
}

/// What the list of kept conversations shows for each (item 46).
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub module: String,
    pub key: String,
    /// Milliseconds the conversation is still kept for; 0 once it ran out.
    pub left_ms: u64,
    pub turns: u64,
    pub warm: bool,
    /// Why it is not kept warm (a code of tests.md), when it is not; empty when it never asked.
    pub reason: String,
    pub pings: u64,
    pub spent_usd: f64,
    /// What the last turn paid to write a cold cache again (item 47).
    pub cold_write_usd: f64,
}

/// Every kept conversation of the workflow in `wf_dir`, by module then key.
pub fn list(wf_dir: &Path, now_ms: u64) -> Vec<Info> {
    let wf = Workflow::load(wf_dir).ok();
    let root = wf_dir.join("state").join("conversations");
    let mut out = vec![];
    for module in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = module.file_name().to_string_lossy().into_owned();
        let block = wf
            .as_ref()
            .and_then(|w| w.blocks.iter().find(|b| b.id == name));
        for file in fs::read_dir(module.path()).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Loaded::Found(c) = load(&path) else {
                continue;
            };
            let hours = block.map_or(c.keep_hours, hours_of);
            let end = c.updated_ms.saturating_add(hours.saturating_mul(HOUR_MS));
            let warm = c.keepwarm.as_ref();
            out.push(Info {
                module: name.clone(),
                key: c.key.clone(),
                left_ms: end.saturating_sub(now_ms),
                turns: if c.turns.is_empty() {
                    c.sessions.len() as u64
                } else {
                    c.turn_count()
                },
                warm: warm.is_some_and(|w| w.state == "on" || w.state == "pending"),
                reason: warm
                    .filter(|w| w.state == "off")
                    .map(|w| w.reason.clone())
                    .unwrap_or_default(),
                pings: warm.map_or(0, |w| w.pings),
                spent_usd: warm.map_or(0.0, |w| w.spent_usd),
                cold_write_usd: c.cold_write_usd,
            });
        }
    }
    out.sort_by(|a, b| (&a.module, &a.key).cmp(&(&b.module, &b.key)));
    out
}

/// A redactor for everything the app knows to hide: model keys and the secret settings of the
/// plugins (item 22).
pub fn redactor(ctx: &Context) -> Redactor {
    let models = ctx.service::<Models>("ai.models");
    let defs: Vec<ModelDef> = models.and_then(|m| m.list().ok()).unwrap_or_default();
    let store = crate::secrets::store(ctx);
    let mut r = Redactor::collect(&defs, |n| std::env::var(n).ok(), store.as_deref(), &[]);
    for secret in crate::ai::tool::plugin_secrets(ctx) {
        r.add(&secret);
    }
    r
}

/// The words a person sees for an `ai_keep` event (tests.md, "Câu chữ").
pub fn keep_text(action: &str, reason: &str, key: &str, turns: u64) -> String {
    match (action, reason) {
        ("resume", _) => format!("Nối tiếp hội thoại {key}, {turns} lượt cũ"),
        ("end", r) => {
            let module = r.strip_prefix("end:").unwrap_or_default();
            format!("Đã kết thúc hội thoại {key} của module {module}")
        }
        ("off", "bad_target") => {
            "Module đích không còn trong workflow hoặc không phải module ai".to_owned()
        }
        ("fresh", "none") => "Bắt đầu mới: chưa có hội thoại".to_owned(),
        ("fresh", "expired") => "Bắt đầu mới: hội thoại đã hết hạn".to_owned(),
        ("fresh", "model_changed") => "Bắt đầu mới: đổi model".to_owned(),
        ("fresh", "tools_changed") => "Bắt đầu mới: đổi công cụ".to_owned(),
        ("fresh", "unreadable") => "Bắt đầu mới: không đọc được tệp hội thoại".to_owned(),
        ("fresh", "too_long") => "Bắt đầu mới: hội thoại quá dài, tóm tắt không được".to_owned(),
        ("off", "bad_key") => "Không giữ hội thoại: khóa rỗng hoặc dài quá 200 ký tự".to_owned(),
        ("off", "too_big") => "Không lưu hội thoại: quá 10 MB".to_owned(),
        ("fresh", "no_session") => "Bắt đầu phiên mới: CLI không trả mã phiên".to_owned(),
        ("fresh", "no_resume") => "Bắt đầu phiên mới: model không khai cách nối tiếp".to_owned(),
        ("fresh", "session_missing") => "Bắt đầu phiên mới: CLI không còn phiên cũ".to_owned(),
        _ => format!("{action}: {reason}"),
    }
}
